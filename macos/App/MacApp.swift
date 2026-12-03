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
        _session = State(initialValue: AppSession(identity: identity))
    }

    var body: some Scene {
        WindowGroup(session.identity.displayName) {
            RootView(session: session)
                .task {
                    delegate.session = session
                    await session.start()
                }
        }
    }
}
