import Client
import SwiftUI
import UI

/// Correct Name: what was heard, what it should be, and whether to remember it.
struct CorrectNameSheet: View {
    @Bindable var model: CorrectNameViewModel
    let onCancel: () -> Void
    let onCorrected: () -> Void

    var body: some View {
        FormSheet(
            MeetingCopy.correctTitle, action: MeetingCopy.correct, isBusy: model.isBusy, canSubmit: model.canCorrect,
            isDirty: model.isDirty, failure: model.failure, onCancel: onCancel, onSubmit: correct
        ) {
            SettingsSection(footer: model.count.map(MeetingCopy.found)) {
                SettingsRow(MeetingCopy.heard) {
                    TextField(MeetingCopy.heardPrompt, text: $model.heard)
                        .textFieldStyle(.roundedBorder)
                        .frame(width: Layout.settingsField)
                }
                SettingsRow(MeetingCopy.shouldBe) {
                    NameField(prompt: MeetingCopy.shouldBePrompt, search: model.name, taken: [model.name.typed]) {
                        model.name.query = $0
                    }
                    .frame(width: Layout.settingsField)
                }
            }
            SettingsSection(footer: MeetingCopy.rememberFooter) {
                SettingsRow(MeetingCopy.remember) {
                    Toggle(MeetingCopy.remember, isOn: $model.remembers).settingsSwitch()
                }
            }
        }
        .task(id: model.spellings) {
            try? await Task.sleep(for: Motion.searchDebounce)
            guard !Task.isCancelled else { return }
            await model.readCount()
        }
    }

    private func correct() {
        Task { if await model.correct() { onCorrected() } }
    }
}

#Preview("Correct name", traits: .sizeThatFitsLayout) {
    CorrectNameSheet(
        model: CorrectNameViewModel(client: MockClient.demo(), id: "meeting-standup", heard: "beta"), onCancel: {},
        onCorrected: {})
}
