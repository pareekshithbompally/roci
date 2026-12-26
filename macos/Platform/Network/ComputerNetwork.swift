import Client
import Darwin
import Foundation
import Network
import SystemConfiguration

/// This Mac's name and where a paired device reaches it: Wi-Fi or Ethernet, its Bonjour name, then Tailscale.
struct ComputerNetwork: PairingNetwork {
    func computerName() -> String {
        SCDynamicStoreCopyComputerName(nil, nil) as String? ?? ProcessInfo.processInfo.hostName
    }

    func reach() -> ComputerReach {
        let interfaces = Self.readInterfaces()
        let local = interfaces.filter { $0.name.hasPrefix("en") && !$0.isSelfAssigned }.map(\.address)
        // The name finds the Mac again when its address changes.
        let name = (SCDynamicStoreCopyLocalHostName(nil) as String?).map { ["\($0).local"] } ?? []
        let away = interfaces.filter(\.isTailscale).map(\.address)
        return ComputerReach(addresses: local + name + away, worksAway: !away.isEmpty)
    }

    /// `reach()` now, then again each time this Mac's networks change.
    func reaches() -> AsyncStream<ComputerReach> {
        AsyncStream { continuation in
            let monitor = NWPathMonitor()
            monitor.pathUpdateHandler = { _ in continuation.yield(reach()) }
            continuation.onTermination = { _ in monitor.cancel() }
            monitor.start(queue: DispatchQueue(label: "computer-reach"))
        }
    }

    private struct Interface {
        let name: String
        let address: String
        private var parts: [Int] { address.split(separator: ".").compactMap { Int($0) } }

        /// 169.254.0.0/16: no network gave it an address.
        var isSelfAssigned: Bool { parts.starts(with: [169, 254]) }

        /// 100.64.0.0/10, on a tunnel.
        var isTailscale: Bool {
            name.hasPrefix("utun") && parts.count == 4 && parts[0] == 100 && (64..<128).contains(parts[1])
        }
    }

    /// The running interfaces' IPv4 addresses.
    private static func readInterfaces() -> [Interface] {
        var first: UnsafeMutablePointer<ifaddrs>?
        guard getifaddrs(&first) == 0 else { return [] }
        defer { freeifaddrs(first) }
        return sequence(first: first, next: { $0?.pointee.ifa_next }).compactMap { entry in
            guard let entry = entry?.pointee, let address = entry.ifa_addr,
                address.pointee.sa_family == sa_family_t(AF_INET), entry.ifa_flags & UInt32(IFF_UP) != 0
            else { return nil }
            var text = [CChar](repeating: 0, count: Int(NI_MAXHOST))
            let read = getnameinfo(
                address, socklen_t(address.pointee.sa_len), &text, socklen_t(text.count), nil, 0, NI_NUMERICHOST)
            guard read == 0 else { return nil }
            let numbers = text.prefix { $0 != 0 }.map { UInt8(bitPattern: $0) }
            return Interface(name: String(cString: entry.ifa_name), address: String(decoding: numbers, as: UTF8.self))
        }
    }
}
