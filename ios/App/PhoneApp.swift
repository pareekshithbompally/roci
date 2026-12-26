import Features
import SwiftUI

/// The iPhone app: a paired client of the Mac (ADR 0030, 0044).
@main
struct PhoneApp: App {
    @State private var session = PhoneSession()
    @Environment(\.scenePhase) private var scenePhase

    var body: some Scene {
        WindowGroup {
            content
                .task { await session.start() }
                .onOpenURL { url in Task { await session.pair(link: url.absoluteString) } }
                .onChange(of: scenePhase) { _, phase in if phase == .active { session.wake() } }
        }
    }

    @ViewBuilder private var content: some View {
        switch session.state {
        case .starting: Color.clear
        case .paired(let model): PhoneView(model: model).id(ObjectIdentifier(model))
        case .unpaired:
            PairingView(
                appName: session.appName, isPairing: session.isPairing, failure: session.failure,
                onLink: { link in Task { await session.pair(link: link) } },
                scanner: { onFound in CodeScanner(onFound: onFound) })
        }
    }
}
