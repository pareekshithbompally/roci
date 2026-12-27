import Client
import Foundation
import Network
import SystemConfiguration

/// This Mac's name and where a paired device reaches it: Wi-Fi or Ethernet, its Bonjour name, then Tailscale.
struct ComputerNetwork: PairingNetwork {
    func computerName() -> String {
        SCDynamicStoreCopyComputerName(nil, nil) as String? ?? ProcessInfo.processInfo.hostName
    }

    func reach() -> ComputerReach {
        let interfaces = NetworkInterface.listRunning()
        let local = interfaces.filter { $0.name.hasPrefix("en") && !$0.isSelfAssigned }.map(\.address)
        // The name finds the Mac again when its address changes.
        let name = (SCDynamicStoreCopyLocalHostName(nil) as String?).map { ["\($0).local"] } ?? []
        let away = interfaces.filter(\.isTailscale).map(\.address)
        return ComputerReach(addresses: local + name + away, worksAway: !away.isEmpty)
    }

    func reaches() -> AsyncStream<ComputerReach> {
        AsyncStream { continuation in
            let monitor = NWPathMonitor()
            monitor.pathUpdateHandler = { _ in continuation.yield(reach()) }
            continuation.onTermination = { _ in monitor.cancel() }
            monitor.start(queue: DispatchQueue(label: "computer-reach"))
        }
    }
}
