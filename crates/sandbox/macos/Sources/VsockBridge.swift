import Darwin
import Foundation
import Virtualization

/// Bridges VirtioVsock ports 4710 (QUIC UDP tunnel to guest `yori-daemon`) and
/// 4711 (guest readiness reporting and live project clone-in).
///
/// Security invariants:
/// - Guest UDP replies are ONLY forwarded back to host loopback ports that
///   recently sent a packet into this bridge (`activeClients`), preventing a
///   compromised guest from probing unrelated host loopback UDP services.
/// - Guest control lines are strictly capped at `maxControlLine` bytes so a
///   hostile guest cannot exhaust host memory.
final class VsockBridge: NSObject, VZVirtioSocketListenerDelegate, @unchecked Sendable {
    static let quicPort: UInt32 = 4710
    static let controlPort: UInt32 = 4711
    private static let maxDatagram = 65_507
    private static let maxControlLine = 65_536
    private static let clientPortTtl: TimeInterval = 120
    private static let maxTrackedClients = 512

    private let state: VmState
    private let udpFd: Int32
    let udpPort: UInt16

    private let quicLock = NSLock()
    private var quicConn: VZVirtioSocketConnection?
    private var quicWriteFd: Int32 = -1

    private let clientsLock = NSLock()
    private var activeClients: [UInt16: Date] = [:]

    private let ctrlLock = NSLock()
    private var ctrlConn: VZVirtioSocketConnection?
    private var pendingCloneSem: DispatchSemaphore?
    private var pendingCloneReply: GuestCloneReply?

    private let udpReadQueue = DispatchQueue(label: "yori.vm.vsock.udp")
    private let ctrlQueue = DispatchQueue(label: "yori.vm.vsock.ctrl")
    private var running = true

    init(state: VmState) throws {
        self.state = state
        let fd = Darwin.socket(AF_INET, SOCK_DGRAM, 0)
        guard fd >= 0 else {
            throw NSError(domain: "VsockBridge", code: Int(errno), userInfo: [NSLocalizedDescriptionKey: "UDP socket failed"])
        }
        var addr = sockaddr_in()
        addr.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
        addr.sin_family = sa_family_t(AF_INET)
        addr.sin_port = 0
        addr.sin_addr = in_addr(s_addr: inet_addr("127.0.0.1"))
        let bindRes = withUnsafePointer(to: &addr) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                Darwin.bind(fd, $0, socklen_t(MemoryLayout<sockaddr_in>.size))
            }
        }
        guard bindRes == 0 else {
            Darwin.close(fd)
            throw NSError(domain: "VsockBridge", code: Int(errno), userInfo: [NSLocalizedDescriptionKey: "UDP bind failed"])
        }
        var bound = sockaddr_in()
        var len = socklen_t(MemoryLayout<sockaddr_in>.size)
        _ = withUnsafeMutablePointer(to: &bound) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                Darwin.getsockname(fd, $0, &len)
            }
        }
        self.udpFd = fd
        self.udpPort = UInt16(bigEndian: bound.sin_port)
        super.init()
        state.setUdpPort(self.udpPort)
        startUdpReadLoop()
    }

    func attach(to socketDevice: VZVirtioSocketDevice) {
        let quicListener = VZVirtioSocketListener()
        quicListener.delegate = self
        socketDevice.setSocketListener(quicListener, forPort: Self.quicPort)

        let ctrlListener = VZVirtioSocketListener()
        ctrlListener.delegate = self
        socketDevice.setSocketListener(ctrlListener, forPort: Self.controlPort)
    }

    func shutdown() {
        running = false
        Darwin.close(udpFd)
        quicLock.lock()
        quicConn?.close()
        quicConn = nil
        quicWriteFd = -1
        quicLock.unlock()

        ctrlLock.lock()
        ctrlConn?.close()
        ctrlConn = nil
        ctrlLock.unlock()
    }

    func listener(
        _ listener: VZVirtioSocketListener,
        shouldAcceptNewConnection connection: VZVirtioSocketConnection,
        from socketDevice: VZVirtioSocketDevice
    ) -> Bool {
        if connection.destinationPort == Self.quicPort {
            acceptQuicConnection(connection)
            return true
        }
        if connection.destinationPort == Self.controlPort {
            acceptControlConnection(connection)
            return true
        }
        return false
    }

    private func recordActiveClient(_ port: UInt16) {
        let now = Date()
        clientsLock.lock()
        defer { clientsLock.unlock() }
        if activeClients.count >= Self.maxTrackedClients {
            let cutoff = now.addingTimeInterval(-Self.clientPortTtl)
            activeClients = activeClients.filter { $0.value >= cutoff }
        }
        activeClients[port] = now
    }

    private func isActiveClient(_ port: UInt16) -> Bool {
        let now = Date()
        clientsLock.lock()
        defer { clientsLock.unlock() }
        guard let seen = activeClients[port] else { return false }
        if now.timeIntervalSince(seen) > Self.clientPortTtl {
            activeClients.removeValue(forKey: port)
            return false
        }
        return true
    }

    private func acceptQuicConnection(_ connection: VZVirtioSocketConnection) {
        quicLock.lock()
        quicConn?.close()
        quicConn = connection
        quicWriteFd = connection.fileDescriptor
        quicLock.unlock()

        let fd = connection.fileDescriptor
        DispatchQueue.global(qos: .userInteractive).async { [weak self] in
            self?.pumpVsockToUdp(fd: fd, conn: connection)
        }
    }

    private func startUdpReadLoop() {
        udpReadQueue.async { [weak self] in
            guard let self else { return }
            var buf = [UInt8](repeating: 0, count: Self.maxDatagram)
            var peer = sockaddr_in()
            while self.running {
                var peerLen = socklen_t(MemoryLayout<sockaddr_in>.size)
                let n = withUnsafeMutablePointer(to: &peer) { ptr in
                    ptr.withMemoryRebound(to: sockaddr.self, capacity: 1) { sa in
                        Darwin.recvfrom(self.udpFd, &buf, buf.count, 0, sa, &peerLen)
                    }
                }
                if n <= 0 {
                    if !self.running { break }
                    continue
                }
                guard peer.sin_addr.s_addr == inet_addr("127.0.0.1") else { continue }
                let clientPort = UInt16(bigEndian: peer.sin_port)
                guard clientPort != 0, clientPort != self.udpPort else { continue }
                self.recordActiveClient(clientPort)
                self.sendFramedToGuest(clientPort: clientPort, payload: buf, count: n)
            }
        }
    }

    private func sendFramedToGuest(clientPort: UInt16, payload: [UInt8], count: Int) {
        quicLock.lock()
        let fd = quicWriteFd
        defer { quicLock.unlock() }
        guard fd >= 0, count <= Self.maxDatagram else { return }

        var frame = [UInt8](repeating: 0, count: 4 + count)
        frame[0] = UInt8(clientPort >> 8)
        frame[1] = UInt8(clientPort & 0xFF)
        frame[2] = UInt8((count >> 8) & 0xFF)
        frame[3] = UInt8(count & 0xFF)
        frame.replaceSubrange(4..<(4 + count), with: payload[0..<count])
        _ = writeAll(fd: fd, bytes: frame)
    }

    private func pumpVsockToUdp(fd: Int32, conn: VZVirtioSocketConnection) {
        var hdr = [UInt8](repeating: 0, count: 4)
        var body = [UInt8](repeating: 0, count: Self.maxDatagram)
        while running {
            guard readExact(fd: fd, into: &hdr, count: 4) else { break }
            let clientPort = (UInt16(hdr[0]) << 8) | UInt16(hdr[1])
            let payloadLen = (Int(hdr[2]) << 8) | Int(hdr[3])
            guard payloadLen > 0, payloadLen <= Self.maxDatagram else { break }
            guard readExact(fd: fd, into: &body, count: payloadLen) else { break }
            // Security: drop any guest packet targeting a port that has no active host flow.
            guard isActiveClient(clientPort) else { continue }

            var dst = sockaddr_in()
            dst.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
            dst.sin_family = sa_family_t(AF_INET)
            dst.sin_port = clientPort.bigEndian
            dst.sin_addr = in_addr(s_addr: inet_addr("127.0.0.1"))
            _ = withUnsafePointer(to: &dst) { ptr in
                ptr.withMemoryRebound(to: sockaddr.self, capacity: 1) { sa in
                    Darwin.sendto(self.udpFd, body, payloadLen, 0, sa, socklen_t(MemoryLayout<sockaddr_in>.size))
                }
            }
        }
        quicLock.lock()
        if quicConn === conn {
            quicConn = nil
            quicWriteFd = -1
        }
        quicLock.unlock()
    }

    private func acceptControlConnection(_ connection: VZVirtioSocketConnection) {
        ctrlLock.lock()
        ctrlConn?.close()
        ctrlConn = connection
        ctrlLock.unlock()

        let fd = connection.fileDescriptor
        ctrlQueue.async { [weak self] in
            self?.pumpControlReads(fd: fd, conn: connection)
        }
    }

    private func pumpControlReads(fd: Int32, conn: VZVirtioSocketConnection) {
        var lineBuf = Data()
        var chunk = [UInt8](repeating: 0, count: 4096)
        while running {
            let n = Darwin.read(fd, &chunk, chunk.count)
            if n <= 0 { break }
            if lineBuf.count + n > Self.maxControlLine {
                // Hostile or broken guest exceeded control frame limit; disconnect.
                break
            }
            lineBuf.append(contentsOf: chunk[0..<n])
            while let nl = lineBuf.firstIndex(of: 0x0A) {
                let line = lineBuf.subdata(in: 0..<nl)
                lineBuf.removeSubrange(0...nl)
                handleGuestControlLine(line)
            }
        }
        conn.close()
        ctrlLock.lock()
        if ctrlConn === conn {
            ctrlConn = nil
            pendingCloneReply = GuestCloneReply(ok: false, guest_path: nil, method: nil, error: "guest control closed")
            pendingCloneSem?.signal()
            pendingCloneSem = nil
        }
        ctrlLock.unlock()
    }

    private func handleGuestControlLine(_ data: Data) {
        if let evt = try? JSONDecoder().decode(GuestReadyEvent.self, from: data) {
            if evt.event == "ready",
               let key = evt.pubkey, !key.isEmpty,
               let fp = evt.fingerprint, !fp.isEmpty {
                state.markReady(pubkey: key, fingerprint: fp)
                return
            }
            if evt.event == "error" {
                state.markError(evt.error ?? "guest bootstrap failed")
                return
            }
        }
        if let cloneReply = try? JSONDecoder().decode(GuestCloneReply.self, from: data) {
            ctrlLock.lock()
            pendingCloneReply = cloneReply
            let sem = pendingCloneSem
            pendingCloneSem = nil
            ctrlLock.unlock()
            sem?.signal()
        }
    }

    /// Notify the guest PID-1 init over vsock port 4711 to stop `yori-daemon`,
    /// sync ext4, and power off cleanly (bounded by a 1 s send timeout).
    func requestGuestShutdown() {
        ctrlLock.lock()
        let fd = ctrlConn?.fileDescriptor ?? -1
        ctrlLock.unlock()
        guard fd >= 0 else { return }
        var tv = timeval(tv_sec: 1, tv_usec: 0)
        _ = setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &tv, socklen_t(MemoryLayout<timeval>.size))
        let msg = Array("{\"cmd\":\"shutdown\"}\n".utf8)
        _ = writeAll(fd: fd, bytes: msg)
    }

    /// Stream a staged git bundle or tar.gz archive in bounded 64 KiB chunks
    /// over vsock port 4711 into the guest (no full-file buffering in RAM).
    func cloneProject(projectName: String, bundlePath: String, isGit: Bool) -> GuestCloneReply {
        let maxArchiveBytes: UInt64 = 2 * 1024 * 1024 * 1024
        guard let attrs = try? FileManager.default.attributesOfItem(atPath: bundlePath),
              let fileSize = attrs[.size] as? UInt64,
              fileSize <= maxArchiveBytes,
              let file = try? FileHandle(forReadingFrom: URL(fileURLWithPath: bundlePath)) else {
            return GuestCloneReply(ok: false, guest_path: nil, method: nil, error: "could not open staged archive (or exceeds 2 GiB limit)")
        }
        defer { try? file.close() }

        let sem = DispatchSemaphore(value: 0)
        ctrlLock.lock()
        guard let conn = ctrlConn else {
            ctrlLock.unlock()
            return GuestCloneReply(ok: false, guest_path: nil, method: nil, error: "guest control channel not connected")
        }
        let fd = conn.fileDescriptor
        pendingCloneReply = nil
        pendingCloneSem = sem
        ctrlLock.unlock()

        let headerObj: [String: Any] = [
            "cmd": "clone_project",
            "project_name": projectName,
            "is_git": isGit,
            "size": fileSize
        ]
        guard var headerData = try? JSONSerialization.data(withJSONObject: headerObj) else {
            return GuestCloneReply(ok: false, guest_path: nil, method: nil, error: "failed to encode clone header")
        }
        headerData.append(0x0A)
        var ok = headerData.withUnsafeBytes { raw in
            writeAllPtr(fd: fd, base: raw.baseAddress!, count: headerData.count)
        }
        var remaining = fileSize
        while ok && remaining > 0 {
            let chunk = (try? file.read(upToCount: 65_536)) ?? Data()
            if chunk.isEmpty { ok = false; break }
            ok = chunk.withUnsafeBytes { raw in
                writeAllPtr(fd: fd, base: raw.baseAddress!, count: chunk.count)
            }
            remaining -= UInt64(chunk.count)
        }
        if !ok {
            ctrlLock.lock()
            pendingCloneSem = nil
            ctrlLock.unlock()
            return GuestCloneReply(ok: false, guest_path: nil, method: nil, error: "failed to stream archive to guest")
        }

        if sem.wait(timeout: .now() + 90) == .timedOut {
            ctrlLock.lock()
            pendingCloneSem = nil
            ctrlConn?.close()
            ctrlConn = nil
            ctrlLock.unlock()
            return GuestCloneReply(ok: false, guest_path: nil, method: nil, error: "guest clone timed out")
        }
        ctrlLock.lock()
        let reply = pendingCloneReply
        ctrlLock.unlock()
        return reply ?? GuestCloneReply(ok: false, guest_path: nil, method: nil, error: "empty guest clone reply")
    }
}

private func writeAll(fd: Int32, bytes: [UInt8]) -> Bool {
    bytes.withUnsafeBytes { raw in
        writeAllPtr(fd: fd, base: raw.baseAddress!, count: bytes.count)
    }
}

private func writeAllPtr(fd: Int32, base: UnsafeRawPointer, count: Int) -> Bool {
    var offset = 0
    while offset < count {
        let written = Darwin.write(fd, base.advanced(by: offset), count - offset)
        if written <= 0 {
            if errno == EINTR { continue }
            return false
        }
        offset += written
    }
    return true
}

private func readExact(fd: Int32, into buf: inout [UInt8], count: Int) -> Bool {
    var offset = 0
    while offset < count {
        let n = buf.withUnsafeMutableBytes { raw in
            Darwin.read(fd, raw.baseAddress!.advanced(by: offset), count - offset)
        }
        if n <= 0 {
            if n < 0 && errno == EINTR { continue }
            return false
        }
        offset += n
    }
    return true
}
