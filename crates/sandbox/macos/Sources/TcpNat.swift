import Darwin
import Foundation

/// Userspace IPv4 TCP NAT bridging guest connections to non-blocking host
/// sockets after `IpFilter` approves the destination IP. Respects guest
/// receive windows, retains unacknowledged bytes for retransmission, re-arms
/// host write sources under backpressure, and defers `SHUT_WR` until flushed.
final class TcpNat: @unchecked Sendable {
    struct Key: Hashable {
        let guestPort: UInt16
        let dstIp: UInt32
        let dstPort: UInt16
    }

    private final class Flow {
        let key: Key
        let guestIp: UInt32
        let fd: Int32
        var hostSeq: UInt32
        var unackedSeq: UInt32
        var unacked = Data()
        var lastSendAt = Date()
        var guestNextSeq: UInt32
        var guestWindow: UInt32 = 65535
        var connected = false
        var guestFin = false
        var hostWriteShutdown = false
        var hostFin = false
        var hostEof = false
        var readSource: DispatchSourceRead?
        var readPaused = false
        var writeSource: DispatchSourceWrite?
        var pendingHostWrite = Data()
        var lastActivity = Date()

        init(key: Key, guestIp: UInt32, fd: Int32, guestSynSeq: UInt32) {
            self.key = key
            self.guestIp = guestIp
            self.fd = fd
            let iss = UInt32.random(in: 1000...UInt32.max - 100_000)
            self.hostSeq = iss
            self.unackedSeq = iss
            self.guestNextSeq = guestSynSeq &+ 1
        }
    }

    private static let mss = 1440
    private static let maxHostSendQueue = 256 * 1024
    private static let maxFlows = 256
    private static let flagFin: UInt8 = 0x01
    private static let flagSyn: UInt8 = 0x02
    private static let flagRst: UInt8 = 0x04
    private static let flagPsh: UInt8 = 0x08
    private static let flagAck: UInt8 = 0x10

    private let queue: DispatchQueue
    private let filterProvider: () -> IpFilter
    private let sendIpPacket: (UInt32, UInt32, UInt8, [UInt8]) -> Bool
    private var flows: [Key: Flow] = [:]
    private var retransmitTimer: DispatchSourceTimer?

    init(
        queue: DispatchQueue,
        filterProvider: @escaping () -> IpFilter,
        sendIpPacket: @escaping (UInt32, UInt32, UInt8, [UInt8]) -> Bool
    ) {
        self.queue = queue
        self.filterProvider = filterProvider
        self.sendIpPacket = sendIpPacket
        startRetransmitTimer()
    }

    func handleSegment(guestIp: UInt32, dstIp: UInt32, tcp: [UInt8]) {
        guard tcp.count >= 20 else { return }
        let guestPort = readU16(tcp, 0)
        let dstPort = readU16(tcp, 2)
        let seq = readU32(tcp, 4)
        let ack = readU32(tcp, 8)
        let dataOffset = Int((tcp[12] >> 4) & 0x0F) * 4
        let flags = tcp[13]
        let window = UInt32(readU16(tcp, 14))
        guard dataOffset >= 20, dataOffset <= tcp.count else { return }

        if filterProvider().isBlocked(dstIp) {
            sendRst(guestIp: guestIp, dstIp: dstIp, guestPort: guestPort, dstPort: dstPort, ack: seq &+ 1)
            return
        }

        let key = Key(guestPort: guestPort, dstIp: dstIp, dstPort: dstPort)
        if (flags & Self.flagRst) != 0 {
            closeFlow(key)
            return
        }
        if (flags & Self.flagSyn) != 0 && (flags & Self.flagAck) == 0 {
            openFlow(key: key, guestIp: guestIp, guestSynSeq: seq, guestWindow: window)
            return
        }
        guard let flow = flows[key] else {
            if (flags & Self.flagFin) == 0 {
                sendRst(guestIp: guestIp, dstIp: dstIp, guestPort: guestPort, dstPort: dstPort, ack: seq &+ 1)
            }
            return
        }
        flow.lastActivity = Date()
        flow.guestWindow = window
        if (flags & Self.flagAck) != 0 {
            processAck(flow: flow, ack: ack)
        }

        let payload = dataOffset < tcp.count ? Array(tcp[dataOffset...]) : []
        if !payload.isEmpty {
            if seq == flow.guestNextSeq && flow.pendingHostWrite.count + payload.count <= Self.maxHostSendQueue {
                flow.guestNextSeq &+= UInt32(payload.count)
                enqueueHostWrite(flow: flow, bytes: payload)
            }
            // If queue is full, do NOT advance guestNextSeq; advertise current window (0 when full).
            sendTcp(flow: flow, seq: flow.hostSeq, flags: Self.flagAck, payload: [])
        }
        let finSeq = seq &+ UInt32(payload.count)
        if (flags & Self.flagFin) != 0 && !flow.guestFin && finSeq == flow.guestNextSeq {
            flow.guestFin = true
            flow.guestNextSeq &+= 1
            sendTcp(flow: flow, seq: flow.hostSeq, flags: Self.flagAck, payload: [])
            maybeShutdownHostWrite(flow: flow)
        }
        if flow.hostFin && flow.guestFin && flow.unacked.isEmpty && ack == flow.hostSeq {
            closeFlow(key)
        }
    }

    func shutdownAll() {
        retransmitTimer?.cancel()
        retransmitTimer = nil
        for key in Array(flows.keys) { closeFlow(key) }
    }

    private func startRetransmitTimer() {
        let timer = DispatchSource.makeTimerSource(queue: queue)
        timer.schedule(deadline: .now() + .milliseconds(250), repeating: .milliseconds(250))
        timer.setEventHandler { [weak self] in
            self?.tickRetransmits()
        }
        timer.resume()
        self.retransmitTimer = timer
    }

    private func tickRetransmits() {
        let now = Date()
        for (key, flow) in flows {
            if now.timeIntervalSince(flow.lastActivity) > 300 {
                closeFlow(key)
                continue
            }
            if !flow.unacked.isEmpty && now.timeIntervalSince(flow.lastSendAt) >= 0.25 {
                let count = min(Self.mss, flow.unacked.count)
                let slice = Array(flow.unacked.prefix(count))
                _ = sendTcp(flow: flow, seq: flow.unackedSeq, flags: Self.flagAck | Self.flagPsh, payload: slice)
                flow.lastSendAt = now
            }
        }
    }

    private func processAck(flow: Flow, ack: UInt32) {
        let delta = ack &- flow.unackedSeq
        if delta > 0 && Int(delta) <= flow.unacked.count {
            flow.unacked.removeFirst(Int(delta))
            flow.unackedSeq = ack
        }
        if flow.readPaused && flow.unacked.count < Int(flow.guestWindow) {
            flow.readPaused = false
            flow.readSource?.resume()
        }
        if flow.hostEof && flow.unacked.isEmpty && !flow.hostFin {
            flow.hostFin = true
            _ = sendTcp(flow: flow, seq: flow.hostSeq, flags: Self.flagFin | Self.flagAck, payload: [])
            flow.hostSeq &+= 1
        }
    }

    private func openFlow(key: Key, guestIp: UInt32, guestSynSeq: UInt32, guestWindow: UInt32) {
        closeFlow(key)
        if flows.count >= Self.maxFlows {
            let cutoff = Date().addingTimeInterval(-60)
            for (k, f) in flows where f.lastActivity < cutoff { closeFlow(k) }
        }
        guard flows.count < Self.maxFlows else {
            sendRst(guestIp: guestIp, dstIp: key.dstIp, guestPort: key.guestPort, dstPort: key.dstPort, ack: guestSynSeq &+ 1)
            return
        }
        let fd = Darwin.socket(AF_INET, SOCK_STREAM, 0)
        guard fd >= 0 else {
            sendRst(guestIp: guestIp, dstIp: key.dstIp, guestPort: key.guestPort, dstPort: key.dstPort, ack: guestSynSeq &+ 1)
            return
        }
        let flags = fcntl(fd, F_GETFL, 0)
        _ = fcntl(fd, F_SETFL, flags | O_NONBLOCK)
        var one: Int32 = 1
        _ = setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &one, socklen_t(MemoryLayout<Int32>.size))

        var addr = sockaddr_in()
        addr.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
        addr.sin_family = sa_family_t(AF_INET)
        addr.sin_port = key.dstPort.bigEndian
        addr.sin_addr = in_addr(s_addr: key.dstIp.bigEndian)

        let rc = withUnsafePointer(to: &addr) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                Darwin.connect(fd, $0, socklen_t(MemoryLayout<sockaddr_in>.size))
            }
        }
        let err = errno
        if rc != 0 && err != EINPROGRESS {
            Darwin.close(fd)
            sendRst(guestIp: guestIp, dstIp: key.dstIp, guestPort: key.guestPort, dstPort: key.dstPort, ack: guestSynSeq &+ 1)
            return
        }

        let flow = Flow(key: key, guestIp: guestIp, fd: fd, guestSynSeq: guestSynSeq)
        flow.guestWindow = max(guestWindow, UInt32(Self.mss))
        flows[key] = flow
        ensureWriteSource(flow: flow)
    }

    private func ensureWriteSource(flow: Flow) {
        guard flow.writeSource == nil else { return }
        let ws = DispatchSource.makeWriteSource(fileDescriptor: flow.fd, queue: queue)
        flow.writeSource = ws
        ws.setEventHandler { [weak self] in
            self?.handleHostWritable(flow: flow)
        }
        ws.resume()
    }

    private func handleHostWritable(flow: Flow) {
        guard flows[flow.key] === flow else { return }
        if !flow.connected {
            var soErr: Int32 = 0
            var len = socklen_t(MemoryLayout<Int32>.size)
            _ = getsockopt(flow.fd, SOL_SOCKET, SO_ERROR, &soErr, &len)
            if soErr != 0 {
                sendRst(guestIp: flow.guestIp, dstIp: flow.key.dstIp, guestPort: flow.key.guestPort, dstPort: flow.key.dstPort, ack: flow.guestNextSeq)
                closeFlow(flow.key)
                return
            }
            flow.connected = true
            sendSynAck(flow: flow)
            flow.hostSeq &+= 1
            flow.unackedSeq = flow.hostSeq
            startHostReader(flow: flow)
        }
        flushHostWrite(flow: flow)
    }

    private func enqueueHostWrite(flow: Flow, bytes: [UInt8]) {
        flow.pendingHostWrite.append(contentsOf: bytes)
        if flow.connected {
            flushHostWrite(flow: flow)
        }
    }

    private func flushHostWrite(flow: Flow) {
        let hadFullQueue = flow.pendingHostWrite.count >= Self.maxHostSendQueue
        var drained = false
        while !flow.pendingHostWrite.isEmpty {
            let sent = flow.pendingHostWrite.withUnsafeBytes { Darwin.send(flow.fd, $0.baseAddress!, flow.pendingHostWrite.count, 0) }
            if sent > 0 {
                flow.pendingHostWrite.removeFirst(sent)
                drained = true
            } else if errno == EAGAIN || errno == EWOULDBLOCK {
                ensureWriteSource(flow: flow)
                if hadFullQueue && drained { sendTcp(flow: flow, seq: flow.hostSeq, flags: Self.flagAck, payload: []) }
                return
            } else {
                sendRst(guestIp: flow.guestIp, dstIp: flow.key.dstIp, guestPort: flow.key.guestPort, dstPort: flow.key.dstPort, ack: flow.guestNextSeq)
                closeFlow(flow.key)
                return
            }
        }
        flow.writeSource?.cancel()
        flow.writeSource = nil
        if hadFullQueue && drained { sendTcp(flow: flow, seq: flow.hostSeq, flags: Self.flagAck, payload: []) }
        maybeShutdownHostWrite(flow: flow)
    }

    private func maybeShutdownHostWrite(flow: Flow) {
        if flow.guestFin && flow.connected && flow.pendingHostWrite.isEmpty && !flow.hostWriteShutdown {
            flow.hostWriteShutdown = true
            Darwin.shutdown(flow.fd, SHUT_WR)
        }
    }

    private func startHostReader(flow: Flow) {
        let rs = DispatchSource.makeReadSource(fileDescriptor: flow.fd, queue: queue)
        flow.readSource = rs
        rs.setEventHandler { [weak self] in
            self?.handleHostReadable(flow: flow)
        }
        rs.resume()
    }

    private func handleHostReadable(flow: Flow) {
        guard flows[flow.key] === flow else { return }
        let room = Int(flow.guestWindow) - flow.unacked.count
        if room <= 0 {
            if !flow.readPaused {
                flow.readPaused = true
                flow.readSource?.suspend()
            }
            return
        }
        var buf = [UInt8](repeating: 0, count: min(room, Self.mss * 4))
        let n = Darwin.recv(flow.fd, &buf, buf.count, 0)
        if n > 0 {
            var offset = 0
            while offset < n {
                let end = min(offset + Self.mss, n)
                let slice = Array(buf[offset..<end])
                _ = sendTcp(flow: flow, seq: flow.hostSeq, flags: Self.flagAck | Self.flagPsh, payload: slice)
                flow.unacked.append(contentsOf: slice)
                flow.hostSeq &+= UInt32(slice.count)
                flow.lastSendAt = Date()
                offset = end
            }
        } else if n == 0 {
            flow.readSource?.cancel()
            flow.readSource = nil
            flow.hostEof = true
            if flow.unacked.isEmpty && !flow.hostFin {
                flow.hostFin = true
                _ = sendTcp(flow: flow, seq: flow.hostSeq, flags: Self.flagFin | Self.flagAck, payload: [])
                flow.hostSeq &+= 1
            }
        } else if errno != EAGAIN && errno != EWOULDBLOCK {
            sendRst(guestIp: flow.guestIp, dstIp: flow.key.dstIp, guestPort: flow.key.guestPort, dstPort: flow.key.dstPort, ack: flow.guestNextSeq)
            closeFlow(flow.key)
        }
    }

    private func advertisedWindow(for flow: Flow) -> UInt16 {
        let free = max(0, Self.maxHostSendQueue - flow.pendingHostWrite.count)
        return UInt16(min(free, 65535))
    }

    private func sendSynAck(flow: Flow) {
        var seg = [UInt8](repeating: 0, count: 24)
        writeU16(&seg, 0, flow.key.dstPort)
        writeU16(&seg, 2, flow.key.guestPort)
        writeU32(&seg, 4, flow.hostSeq)
        writeU32(&seg, 8, flow.guestNextSeq)
        seg[12] = 0x60
        seg[13] = Self.flagSyn | Self.flagAck
        writeU16(&seg, 14, 65535)
        seg[20] = 2; seg[21] = 4; writeU16(&seg, 22, UInt16(Self.mss))
        let csum = transportChecksum(srcIp: flow.key.dstIp, dstIp: flow.guestIp, proto: 6, segment: seg)
        writeU16(&seg, 16, csum)
        _ = sendIpPacket(flow.key.dstIp, flow.guestIp, 6, seg)
    }

    @discardableResult
    private func sendTcp(flow: Flow, seq: UInt32, flags: UInt8, payload: [UInt8]) -> Bool {
        var seg = [UInt8](repeating: 0, count: 20 + payload.count)
        writeU16(&seg, 0, flow.key.dstPort)
        writeU16(&seg, 2, flow.key.guestPort)
        writeU32(&seg, 4, seq)
        writeU32(&seg, 8, flow.guestNextSeq)
        seg[12] = 0x50
        seg[13] = flags
        writeU16(&seg, 14, advertisedWindow(for: flow))
        if !payload.isEmpty { seg.replaceSubrange(20..<(20 + payload.count), with: payload) }
        let csum = transportChecksum(srcIp: flow.key.dstIp, dstIp: flow.guestIp, proto: 6, segment: seg)
        writeU16(&seg, 16, csum)
        return sendIpPacket(flow.key.dstIp, flow.guestIp, 6, seg)
    }

    private func sendRst(guestIp: UInt32, dstIp: UInt32, guestPort: UInt16, dstPort: UInt16, ack: UInt32) {
        var seg = [UInt8](repeating: 0, count: 20)
        writeU16(&seg, 0, dstPort)
        writeU16(&seg, 2, guestPort)
        writeU32(&seg, 4, 0)
        writeU32(&seg, 8, ack)
        seg[12] = 0x50
        seg[13] = Self.flagRst | Self.flagAck
        let csum = transportChecksum(srcIp: dstIp, dstIp: guestIp, proto: 6, segment: seg)
        writeU16(&seg, 16, csum)
        _ = sendIpPacket(dstIp, guestIp, 6, seg)
    }

    private func closeFlow(_ key: Key) {
        guard let flow = flows.removeValue(forKey: key) else { return }
        if flow.readPaused {
            flow.readSource?.resume()
        }
        flow.readSource?.cancel()
        flow.writeSource?.cancel()
        Darwin.close(flow.fd)
    }
}
