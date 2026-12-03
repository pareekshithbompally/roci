import Client
import Features
import SwiftUI

/// The app's scenes.
struct MacApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var delegate
    @State private var session: AppSession

    init() {
        guard let identity = AppIdentity.fromBundle() else {
            fatalError("This build has no identity values: build it with scripts/build-macos.sh.")
        }
        let session = AppSession(identity: identity)
        _session = State(initialValue: session)
        // Before the first event, so an answer that launched the app reaches the backend.
        delegate.session = session
    }

    var body: some Scene {
        WindowGroup(session.identity.displayName) {
            RootView(session: session)
                .task { await session.start() }
        }
    }
}
