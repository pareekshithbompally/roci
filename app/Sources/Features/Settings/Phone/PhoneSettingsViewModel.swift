import Client
import Foundation
import Observation
import UI

/// Settings › iPhone: the code that pairs one, and the ones paired.
@Observable @MainActor
public final class PhoneSettingsViewModel {
    public let saving = SaveTracker()
    public private(set) var devices: [PairedDevice] = []
    /// The code on screen; nil until it is asked for.
    public private(set) var invite: PairingInvite?
    private var connected: Set<String> = []

    private let client: any BackendClient

    public init(client: any BackendClient) {
        self.client = client
    }

    public func load() async {
        await saving.load { devices = try await client.listPairedDevices() }
    }

    /// Keeps the list as it is while the pane shows.
    public func follow() async {
        let client = client
        await withDiscardingTaskGroup { group in
            group.addTask {
                for await ids in client.connectedDevices() { await self.setConnected(ids) }
            }
            group.addTask {
                for await _ in client.changes({ $0 == .settingChanged(.pairing) }) { await self.reload() }
            }
        }
    }

    private func setConnected(_ ids: Set<String>) { connected = ids }

    private func reload() async {
        let pairings = Set(devices.map(\.pairedAt))
        await load()
        // A device paired now used the code up.
        if devices.contains(where: { !pairings.contains($0.pairedAt) }) { invite = nil }
    }

    public func showCode() async {
        await saving.run { invite = try await client.makePairingInvite() }
    }

    public func hideCode() async {
        guard invite != nil else { return }
        invite = nil
        await client.cancelPairingInvite()
    }

    /// Hides `invite` when it stops working.
    public func hideOnceExpired(_ invite: PairingInvite) async {
        try? await Task.sleep(for: .seconds(invite.expiresAt.timeIntervalSinceNow))
        if !Task.isCancelled, self.invite == invite { await hideCode() }
    }

    public func remove(_ device: PairedDevice) async {
        await saving.run {
            try await client.removePairedDevice(id: device.id)
            devices.removeAll { $0.id == device.id }
        }
    }

    public func presence(of device: PairedDevice) -> String {
        connected.contains(device.id)
            ? String(localized: "Connected now")
            : String(localized: "Last seen \(device.lastSeenAt.formatted(.relative(presentation: .named)))")
    }
}
