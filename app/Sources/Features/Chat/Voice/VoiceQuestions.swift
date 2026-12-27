import Client
import SwiftUI

extension View {
    /// What dictating and talking must ask, over whatever shows: another use of the microphone, a permission, a failure.
    func asksAboutVoice(_ voice: VoiceViewModel, openSettings: @escaping (SettingsPane) -> Void) -> some View {
        modifier(VoiceQuestions(voice: voice, openSettings: openSettings))
    }
}

private struct VoiceQuestions: ViewModifier {
    let voice: VoiceViewModel
    let openSettings: (SettingsPane) -> Void

    func body(content: Content) -> some View {
        content
            .modifier(SwitchQuestion(voice: voice))
            .alert(
                VoiceCopy.permissionTitle,
                isPresented: Binding(
                    get: { voice.permissionOffer != nil }, set: { if !$0 { voice.dismissPermissionOffer() } }),
                presenting: voice.permissionOffer
            ) { _ in
                Button(VoiceCopy.openSystemSettings) { voice.openPermissionSettings() }
                Button("Cancel", role: .cancel) { voice.dismissPermissionOffer() }
            } message: { kind in
                Text(VoiceCopy.permissionMessage(kind))
            }
            .alert(
                voice.failure?.code == .computerBusy ? VoiceCopy.macBusy : VoiceCopy.startFailed,
                isPresented: Binding(get: { voice.failure != nil }, set: { if !$0 { voice.failure = nil } }),
                presenting: voice.failure
            ) { failure in
                if case .openSettings(let pane) = failure.recovery {
                    Button(VoiceCopy.openSettings) { openSettings(pane) }
                }
                Button("OK", role: .cancel) {}
            } message: { failure in
                Text(failure.text)
            }
    }
}

/// The microphone is taken: whether to stop what has it. An alert on the iPhone, where a dialog points at a view.
private struct SwitchQuestion: ViewModifier {
    let voice: VoiceViewModel

    func body(content: Content) -> some View {
        #if os(macOS)
            content.confirmationDialog(title, isPresented: isAsking, presenting: voice.micSwitch, actions: actions) {
                Text($0.reason)
            }
        #else
            content.alert(title, isPresented: isAsking, presenting: voice.micSwitch, actions: actions) {
                Text($0.reason)
            }
        #endif
    }

    private var title: String { voice.micSwitch.map { VoiceCopy.switchQuestion($0.holder) } ?? "" }

    private var isAsking: Binding<Bool> {
        Binding(get: { voice.micSwitch != nil }, set: { if !$0 { voice.dismissSwitch() } })
    }

    @ViewBuilder private func actions(_ request: VoiceViewModel.MicSwitch) -> some View {
        Button(VoiceCopy.switchMic) { Task { await voice.confirmSwitch() } }
        Button("Cancel", role: .cancel) { voice.dismissSwitch() }
    }
}
