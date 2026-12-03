import Client
import Features
import SwiftUI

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
            ContentUnavailableView(
                "\(session.identity.displayName) couldn't start", systemImage: "exclamationmark.triangle",
                description: Text(error.text))
        }
    }
}
