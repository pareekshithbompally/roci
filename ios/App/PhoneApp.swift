import AppIntents
import Features
import SwiftUI

/// The iPhone app: a paired client of the Mac (ADR 0030, 0044).
@main
struct PhoneApp: App {
    @State private var session: PhoneSession
    @Environment(\.scenePhase) private var scenePhase

    /// iOS's own buttons may start the app off the screen, so what they act on is ready before any window.
    init() {
        let session = PhoneSession()
        _session = State(initialValue: session)
        let speech = session.speech
        let actions = DictationActions(onToggle: speech.toggle, onCloseMicrophone: speech.closeMicrophone)
        AppDependencyManager.shared.add(dependency: actions)
    }

    var body: some Scene {
        WindowGroup {
            content
                .dictates(with: session.shownSpeech, appName: session.appName)
                .task { await session.start() }
                .onOpenURL { url in Task { await session.open(url) } }
                .onChange(of: scenePhase) { _, phase in
                    switch phase {
                    case .active: session.returnToFront()
                    case .background: session.leaveFront()
                    default: break
                    }
                }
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
                onDictate: session.speech.dictate, onSample: session.openSample,
                scanner: { onFound, isOff in CodeScanner(isOff: isOff, onFound: onFound) })
        }
    }
}
