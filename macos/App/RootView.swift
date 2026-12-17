import Client
import Features
import SwiftUI
import UI

/// The window's content: the app's mark shimmering until the backend is up, then the app fading in over it.
struct RootView: View {
    let session: AppSession

    var body: some View {
        Group {
            switch session.state {
            case .starting:
                AppMark(size: IconSize.xLarge, tint: Palette.tertiaryText)
                    .shimmering()
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .transition(.opacity)
            case .ready(let shell):
                ShellView(model: shell)
                    .transition(.opacity)
            case .failed(let error):
                EmptyState(
                    "\(session.identity.displayName) couldn't start", systemImage: "exclamationmark.triangle",
                    message: error.text, action: error.code == .newerData ? update : nil
                )
                .transition(.opacity)
            }
        }
        .motion(value: isStarting)
    }

    /// What opens data a newer version saved.
    private var update: PageAction {
        PageAction(
            String(localized: "Check for Updates…"), systemImage: "arrow.down.circle", action: session.updates.check)
    }

    private var isStarting: Bool {
        if case .starting = session.state { true } else { false }
    }
}
