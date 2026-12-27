import BackendClients
import Darwin

/// One of this device's running network interfaces, on the Mac and the iPhone alike.
struct NetworkInterface {
    let name: String
    /// IPv4.
    let address: String

    /// 169.254.0.0/16: no network gave it an address.
    var isSelfAssigned: Bool { address.hasPrefix("169.254.") }

    /// On a tunnel: a phone company gives addresses in Tailscale's range too.
    var isTailscale: Bool { name.hasPrefix("utun") && TailscaleAddress.matches(address) }

    static func listRunning() -> [NetworkInterface] {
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
            return NetworkInterface(
                name: String(cString: entry.ifa_name), address: String(decoding: numbers, as: UTF8.self))
        }
    }
}
