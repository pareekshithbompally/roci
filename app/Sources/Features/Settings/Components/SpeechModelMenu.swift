import Client
import SwiftUI
import UI

/// The speech model's menu, the one setting Default Models and Speech & Vocabulary both show.
struct SpeechModelMenu: View {
    private let title: String
    private let model: DefaultModelsViewModel
    private let onDevice: OnDeviceViewModel

    init(_ title: String, model: DefaultModelsViewModel, onDevice: OnDeviceViewModel) {
        self.title = title
        self.model = model
        self.onDevice = onDevice
    }

    var body: some View {
        let ref: (SpeechModelOption) -> ModelRef? = { .init(provider: $0.provider, model: $0.model) }
        ModelMenu(
            title: title, value: name, selection: model.speech, leading: [(nil, String(localized: "None"))],
            groups: model.speechChoices.menuGroups(ref), progress: onDevice.progress, choose: model.setSpeech,
            setUp: setUp
        ) {
            Text(name)
        }
        .settingsMenu()
    }

    private var name: String {
        guard let speech = model.speech else { return String(localized: "None") }
        return model.speechChoices.first { $0.provider == speech.provider && $0.model == speech.model }?.label
            ?? speech.model
    }

    /// Runs a model's step (its download, or Speech Recognition access); the model is chosen once it's ready.
    private func setUp(_ step: SetupStep, _ choice: ModelRef?) async {
        model.choose(onceReady: choice)
        switch step {
        case .download(let id, _):
            if let failure = await onDevice.download(id) { model.saving.report(failure) }
        case .allowSpeechRecognition: await model.allowSpeechRecognition()
        default: break
        }
    }
}

extension View {
    /// Keeps a pane's speech models current: after a download, and after access granted in System Settings.
    func followsSpeechModels(of model: DefaultModelsViewModel, onDevice: OnDeviceViewModel) -> some View {
        modifier(FollowsSpeechModels(model: model, onDevice: onDevice))
    }
}

private struct FollowsSpeechModels: ViewModifier {
    let model: DefaultModelsViewModel
    let onDevice: OnDeviceViewModel
    @Environment(\.scenePhase) private var scenePhase

    func body(content: Content) -> some View {
        content
            .onChange(of: onDevice.models) { Task { await model.reloadSpeech() } }
            .onChange(of: scenePhase) { _, phase in
                if phase == .active { Task { await model.reloadSpeech() } }
            }
    }
}
