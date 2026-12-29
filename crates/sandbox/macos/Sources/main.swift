import Darwin
import Foundation

@_silgen_name("flock")
private func c_flock(_ fd: Int32, _ operation: Int32) -> Int32

private final class SendableBox<T>: @unchecked Sendable {
    var value: T?
}

@main
struct YoriVmMain {
    static func main() {
        let args = CommandLine.arguments
        if args.count >= 2 && args[1] == "self-test" {
            runSelfTests()
            exit(0)
        }
        guard args.count >= 4, args[1] == "run", args[2] == "--launch" else {
            fputs("usage: yori-vm run --launch <launch.json> | yori-vm self-test\n", stderr)
            exit(2)
        }
        let launchPath = args[3]
        guard let data = try? Data(contentsOf: URL(fileURLWithPath: launchPath)),
              let spec = try? JSONDecoder().decode(LaunchSpec.self, from: data) else {
            fputs("yori-vm: could not read launch spec at \(launchPath)\n", stderr)
            exit(1)
        }

        let state = VmState(network: spec.network, configHash: spec.config_hash)
        let vmLockFd = acquireVmLock(stateDir: spec.state_dir)
        guard vmLockFd >= 0 else {
            fputs("yori-vm: another sandbox VM instance is already running for \(spec.state_dir)\n", stderr)
            exit(1)
        }
        let serverBox = SendableBox<ControlServer>()
        let runnerBox = SendableBox<VmRunner>()

        let runner = VmRunner(spec: spec, state: state) {
            serverBox.value?.stop()
            Darwin.close(vmLockFd)
            exit(0)
        }
        runnerBox.value = runner

        do {
            let server = try ControlServer(
                socketPath: spec.control_socket,
                state: state,
                onStop: { runnerBox.value?.requestStop() },
                onClone: { name, path, isGit in
                    runnerBox.value?.cloneProject(projectName: name, bundlePath: path, isGit: isGit)
                        ?? GuestCloneReply(ok: false, guest_path: nil, method: nil, error: "runner gone")
                }
            )
            serverBox.value = server
            server.start()
            installSignalHandlers(onStop: { runnerBox.value?.requestStop() })
            try runner.start()
            dispatchMain()
        } catch {
            state.markError("startup error: \(error.localizedDescription)")
            fputs("yori-vm: \(error.localizedDescription)\n", stderr)
            serverBox.value?.stop()
            exit(1)
        }
    }

    private static func acquireVmLock(stateDir: String) -> Int32 {
        let lockPath = stateDir + "/vm.lock"
        let fd = Darwin.open(lockPath, O_CREAT | O_RDWR, 0o600)
        guard fd >= 0 else { return -1 }
        if c_flock(fd, LOCK_EX | LOCK_NB) != 0 {
            Darwin.close(fd)
            return -1
        }
        return fd
    }

    nonisolated(unsafe) private static var signalSources: [DispatchSourceSignal] = []

    private static func installSignalHandlers(onStop: @escaping @Sendable () -> Void) {
        signal(SIGPIPE, SIG_IGN)
        signal(SIGTERM, SIG_IGN)
        signal(SIGINT, SIG_IGN)
        let term = DispatchSource.makeSignalSource(signal: SIGTERM, queue: .main)
        term.setEventHandler { onStop() }
        term.resume()
        let intr = DispatchSource.makeSignalSource(signal: SIGINT, queue: .main)
        intr.setEventHandler { onStop() }
        intr.resume()
        signalSources = [term, intr]
    }

    private static func check(_ condition: Bool, _ message: String) {
        if !condition {
            fputs("yori-vm self-test FAILED: \(message)\n", stderr)
            exit(1)
        }
    }

    private static func runSelfTests() {
        let filter = IpFilter(hostSubnets: [
            IpFilter.Subnet(network: 0x0A00_0000, mask: 0xFF00_0000),
            IpFilter.Subnet(network: 0xCB00_710A, mask: 0xFFFF_FFFF) // /32 host interface IP
        ])
        check(filter.isBlocked(0x7F00_0001), "loopback must be blocked")
        check(filter.isBlocked(0xC0A8_0101), "192.168.1.1 must be blocked")
        check(filter.isBlocked(0x0A00_0005), "10.0.0.5 must be blocked")
        check(filter.isBlocked(0xAC10_0001), "172.16.0.1 must be blocked")
        check(filter.isBlocked(0xA9FE_A9FE), "169.254.169.254 metadata must be blocked")
        check(filter.isBlocked(0x6440_0001), "100.64.0.1 CGNAT must be blocked")
        check(filter.isBlocked(0xCB00_710A), "/32 host interface IP must be blocked")
        check(!filter.isBlocked(0x0101_0101), "1.1.1.1 must be allowed")
        check(!filter.isBlocked(0x8C52_7904), "140.82.121.4 (GitHub) must be allowed")
        let resolvers = filter.allowedResolvers()
        check(!resolvers.isEmpty, "must have at least one public DNS resolver")
        for r in resolvers {
            let raw = inet_addr(r)
            check(raw != INADDR_NONE && !filter.isBlocked(UInt32(bigEndian: raw)), "resolver \(r) must not be blocked")
        }
        let sampleQuery = [UInt8](repeating: 0, count: 12)
        check(IpFilter.dnsServfailReply(forQuery: sampleQuery)[3] & 0x0F == 2, "SERVFAIL rcode must be 2")
        let failedFilter = IpFilter(hostSubnets: nil)
        check(failedFilter.isBlocked(0x0101_0101), "failed host subnet discovery must fail closed")
        print("yori-vm self-test: ok")
    }
}
