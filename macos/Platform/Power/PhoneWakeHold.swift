import Client
import Foundation

/// Keeps this Mac from sleeping on its own, for its paired iPhones: only while that is on, one is paired and it is plugged in.
@MainActor
final class PhoneWakeHold {
    private let client: any BackendClient
    private lazy var power = PowerSource { [weak self] in self?.review() }
    private var following: Task<Void, Never>?
    private var isWanted = false
    /// What holds the Mac awake (its display still sleeps); nil while it may sleep.
    private var activity: (any NSObjectProtocol)?

    init(client: any BackendClient) {
        self.client = client
    }

    func start() {
        let changes = client.changes { $0 == .settingChanged(.pairing) }
        following = Task { [weak self] in
            await self?.read()
            for await _ in changes { await self?.read() }
        }
    }

    func stop() {
        following?.cancel()
        isWanted = false
        review()
    }

    private func read() async {
        // One that can't be read leaves things as they are.
        guard let isOn = try? await client.getKeepsAwake(), let devices = try? await client.listPairedDevices(),
            !Task.isCancelled
        else { return }
        isWanted = isOn && !devices.isEmpty
        review()
    }

    private func review() {
        let holds = isWanted && power.isPluggedIn
        if holds, activity == nil {
            activity = ProcessInfo.processInfo.beginActivity(
                options: .idleSystemSleepDisabled, reason: "Reachable from a paired iPhone")
        } else if !holds, let held = activity {
            ProcessInfo.processInfo.endActivity(held)
            activity = nil
        }
    }
}
