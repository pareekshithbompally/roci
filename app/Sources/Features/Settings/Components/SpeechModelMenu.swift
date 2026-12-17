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
        let name = model.speechName ?? String(localized: "None")
        ModelMenu(title: title, value: name) {
            SpeechModelItems(model: model, onDevice: onDevice, leading: [(nil, String(localized: "None"))]) {
                EmptyView()
            }
        } label: {
            Text(name)
        }
        .settingsMenu()
    }
}

/// The speech models to choose from: the settings' menu and the mic's right click.
struct SpeechModelItems<Footer: View>: View {
    let model: DefaultModelsViewModel
    let onDevice: OnDeviceViewModel
    var leading: [(value: ModelRef?, label: String)] = []
    @ViewBuilder let footer: () -> Footer

    var body: some View {
        let ref: (SpeechModelOption) -> ModelRef? = { .init(provider: $0.provider, model: $0.model) }
        ModelMenuItems(
            selection: model.speech, leading: leading, groups: model.speechChoices.menuGroups(ref),
            progress: progress, choose: model.setSpeech, setUp: setUp, footer: footer)
    }

    /// This Mac's downloads, and Apple's, which reports no fraction.
    private var progress: [String: Double?] {
        var all = onDevice.progress
        if model.isDownloadingSpeechLanguage, let key = SetupStep.downloadSpeechLanguage.downloadKey {
            all.updateValue(nil, forKey: key)
        }
        return all
    }

    /// Runs a model's step (its download, or Speech Recognition access); the model is chosen once it's ready.
    private func setUp(_ step: SetupStep, _ choice: ModelRef?) async {
        model.choose(onceReady: choice)
        switch step {
        case .download(let id, _):
            if let failure = await onDevice.download(id) { model.saving.report(failure) }
        case .allowSpeechRecognition: await model.allowSpeechRecognition()
        case .downloadSpeechLanguage: await model.downloadSpeechLanguage()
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
