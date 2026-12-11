import Sparkle
import SwiftUI

/// The app's one software updater (Sparkle's standard controller): whether a check can start now, and the check.
@Observable @MainActor
final class SoftwareUpdate {
    @ObservationIgnored private let controller = SPUStandardUpdaterController(
        startingUpdater: true, updaterDelegate: nil, userDriverDelegate: nil)
    @ObservationIgnored private var watch: NSKeyValueObservation?
    /// Sparkle's `canCheckForUpdates`: false while a check or an update is under way.
    private(set) var canCheck = false

    init() {
        watch = controller.updater.observe(\.canCheckForUpdates, options: [.initial, .new]) { [weak self] updater, _ in
            MainActor.assumeIsolated { self?.canCheck = updater.canCheckForUpdates }
        }
    }

    func check() {
        controller.updater.checkForUpdates()
    }
}

/// "Check for Updates…" in the app menu and the menu bar item.
struct CheckForUpdatesButton: View {
    let updates: SoftwareUpdate

    var body: some View {
        Button(String(localized: "Check for Updates…"), action: updates.check).disabled(!updates.canCheck)
    }
}
