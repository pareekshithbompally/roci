import AppIntents
import Features
import SwiftUI

/// The iPhone app: a paired client of one Mac at a time (ADR 0030, 0044, 0049).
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
        case .paired(let model): PhoneView(model: model, scanner: { scan($0, $1) }).id(ObjectIdentifier(model))
        case .unpaired:
            PairingView(
                appName: session.appName, computers: session.computers, onDictate: session.speech.dictate,
                onSample: session.openSample, scanner: { scan($0, $1) })
        }
    }

    private func scan(_ onFound: @escaping (String) -> Void, _ isOff: Binding<Bool>) -> CodeScanner {
        CodeScanner(isOff: isOff, onFound: onFound)
    }
}
