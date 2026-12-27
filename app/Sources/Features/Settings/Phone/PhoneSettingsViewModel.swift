import Client
import Foundation
import Observation
import UI

/// Settings › iPhone: the code that pairs one, the ones paired, and how they reach this Mac.
@Observable @MainActor
public final class PhoneSettingsViewModel {
    public let saving = SaveTracker()
    public private(set) var devices: [PairedDevice] = []
    /// The code on screen; nil until it is asked for.
    public private(set) var invite: PairingInvite?
    /// An iPhone reaches this Mac from any network, not only its own; nil until read.
    private(set) var worksAway: Bool?
    private(set) var keepsAwake = false
    private var connected: Set<String> = []

    private let client: any BackendClient
    private let system: any SystemServices

    public init(client: any BackendClient, system: any SystemServices) {
        self.client = client
        self.system = system
    }

    public func load() async {
        await saving.load {
            devices = try await client.listPairedDevices()
            keepsAwake = try await client.getKeepsAwake()
        }
    }

    /// Keeps the list as it is while the pane shows.
    public func follow() async {
        let (client, reaches) = (client, system.reaches())
        await withDiscardingTaskGroup { group in
            group.addTask {
                for await ids in client.connectedDevices() { await self.setConnected(ids) }
            }
            group.addTask {
                for await reach in reaches { await self.setWorksAway(reach.worksAway) }
            }
            group.addTask {
                for await _ in client.changes({ $0 == .settingChanged(.pairing) }) { await self.reload() }
            }
        }
    }

    private func setConnected(_ ids: Set<String>) { connected = ids }
    private func setWorksAway(_ works: Bool) { worksAway = works }

    func setKeepsAwake(_ on: Bool) async {
        keepsAwake = on
        let isSaved = await saving.run { try await client.setKeepsAwake(on) }
        if !isSaved { keepsAwake = !on }
    }

    private var tailscale: String? { TailscaleApp.macBundleIds.first { system.icon(bundleId: $0) != nil } }

    /// What the button that makes this Mac work away says: open Tailscale, or get it first.
    var tailscaleTitle: String { tailscale == nil ? TailscaleApp.getTitle : TailscaleApp.openTitle }

    /// What is left to do for an iPhone to reach this Mac from anywhere; nil until read.
    func awayDetail(appName: String) -> String? {
        worksAway.map {
            $0
                ? String(localized: "Finish on your iPhone: \(appName) › Settings › \(SharedCopy.awayFromHome)")
                : String(localized: "Needs Tailscale on this Mac and on your iPhone")
        }
    }

    func openTailscale() {
        if let tailscale {
            system.openApp(bundleId: tailscale)
        } else if let url = TailscaleApp.macDownload {
            system.open(url)
        }
    }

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

    func isConnected(_ device: PairedDevice) -> Bool { connected.contains(device.id) }

    public func presence(of device: PairedDevice) -> String {
        isConnected(device)
            ? SharedCopy.connected
            : String(localized: "Last seen \(device.lastSeenAt.formatted(.relative(presentation: .named)))")
    }
}
