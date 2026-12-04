import Client
import Features
import SwiftUI
import UI

/// The window's content: a launch state until the backend is up, then the app.
struct RootView: View {
    let session: AppSession

    var body: some View {
        switch session.state {
        case .starting:
            ProgressView()
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        case .ready(let shell):
            ShellView(model: shell)
        case .failed(let error):
            EmptyState(
                "\(session.identity.displayName) couldn't start", systemImage: "exclamationmark.triangle",
                message: error.text)
        }
    }
}
