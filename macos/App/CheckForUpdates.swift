import Combine
import Sparkle
import SwiftUI

/// Whether the updater can check now (Sparkle's `canCheckForUpdates`), for the menu item's enabled state.
@MainActor
final class CheckForUpdatesViewModel: ObservableObject {
    @Published var canCheckForUpdates = false

    init(updater: SPUUpdater) {
        updater.publisher(for: \.canCheckForUpdates).assign(to: &$canCheckForUpdates)
    }
}

/// "Check for Updates…", as Sparkle's SwiftUI guide builds it (in the app menu and the menu bar item).
struct CheckForUpdatesView: View {
    @ObservedObject private var model: CheckForUpdatesViewModel
    private let updater: SPUUpdater

    init(updater: SPUUpdater) {
        self.updater = updater
        model = CheckForUpdatesViewModel(updater: updater)
    }

    var body: some View {
        Button(String(localized: "Check for Updates…"), action: updater.checkForUpdates)
            .disabled(!model.canCheckForUpdates)
    }
}
