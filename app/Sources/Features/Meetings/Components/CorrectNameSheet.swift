#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// Correct Name: what was heard, what it should be, and whether to remember it. ⋯ opens it as a sheet, a name in the text
    /// as a popover (`CorrectNameHere`).
    struct CorrectNameSheet: View {
        @Bindable var model: CorrectNameViewModel
        let onCancel: () -> Void
        let onCorrected: () -> Void
        @FocusState private var isNaming: Bool

        var body: some View {
            FormSheet(
                MeetingCopy.correctTitle, action: MeetingCopy.correct, isBusy: model.isBusy,
                canSubmit: model.canCorrect,
                isDirty: model.isDirty, failure: model.failure, onCancel: onCancel, onSubmit: correct
            ) {
                SettingsSection(footer: MeetingCopy.found(model.count)) {
                    SettingsRow(MeetingCopy.heard) {
                        TextField(MeetingCopy.heardPrompt, text: $model.heard)
                            .textFieldStyle(.roundedBorder)
                            .frame(width: Layout.settingsField)
                    }
                    SettingsRow(MeetingCopy.shouldBe) {
                        NameField(prompt: MeetingCopy.shouldBePrompt, search: model.name)
                            .focused($isNaming)
                            .frame(width: Layout.settingsField)
                    }
                }
                SettingsSection(footer: MeetingCopy.rememberFooter) {
                    SettingsRow(MeetingCopy.remember) {
                        Toggle(MeetingCopy.remember, isOn: $model.remembers).settingsSwitch()
                    }
                }
            }
            // What was heard is already there: the right name is next.
            .onAppear { isNaming = !model.heard.isEmpty }
            .onTypingPause(in: model.spellings) { await model.readCount() }
        }

        private func correct() {
            Task { if await model.correct() { onCorrected() } }
        }
    }

    /// Correct Name at the words it is about: the same form, its fields kept while the popover is open.
    struct CorrectNameHere: View {
        @State var model: CorrectNameViewModel
        let onCancel: () -> Void
        let onCorrected: () -> Void

        var body: some View {
            CorrectNameSheet(model: model, onCancel: onCancel, onCorrected: onCorrected)
        }
    }

    #Preview("Correct name", traits: .sizeThatFitsLayout) {
        CorrectNameSheet(
            model: CorrectNameViewModel(client: MockClient.demo(), id: "meeting-standup", heard: "beta"), onCancel: {},
            onCorrected: {})
    }
#endif
