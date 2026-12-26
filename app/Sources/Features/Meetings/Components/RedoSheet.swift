#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// Redo Meeting: the transcript or only the summary, on which model, told which names, and what to change.
    /// Every row stays whatever is chosen, so the sheet keeps one size.
    struct RedoSheet: View {
        @Bindable var model: RedoViewModel
        let onCancel: () -> Void
        let onRedo: () -> Void

        var body: some View {
            FormSheet(
                MeetingCopy.redoTitle, action: MeetingCopy.redo, canSubmit: model.canRun, isDirty: !model.note.isEmpty,
                onCancel: onCancel, onSubmit: onRedo
            ) {
                SettingsSection(footer: MeetingCopy.redoNote(model.scope, model: model.speechModel)) {
                    SettingsRow(MeetingCopy.redoTranscript) {
                        Toggle(MeetingCopy.redoTranscript, isOn: $model.redoesTranscript)
                            .settingsSwitch()
                            .disabled(!model.canRetranscribe)
                    }
                    SettingsRow(MeetingCopy.model) { models }
                    SettingsRow(MeetingCopy.languages) { languages.disabled(!model.redoesTranscript) }
                }
                SettingsSection(footer: MeetingCopy.replaces) {
                    SettingsRow(MeetingCopy.names) { names }
                    SettingsRow(MeetingCopy.changes) {
                        TextField(MeetingCopy.changeExample, text: $model.note, axis: .vertical)
                            .lineLimit(3, reservesSpace: true)
                            .textFieldStyle(.roundedBorder)
                            .frame(width: Layout.settingsField)
                    }
                }
            }
        }

        /// The model of the step being redone.
        private var models: some View {
            let name = model.modelName ?? MeetingCopy.chooseModel
            return ModelMenu(title: MeetingCopy.model, value: name) {
                ModelMenuItems(selection: model.model, groups: groups, choose: { model.model = $0 })
                if model.redoesTranscript, let last = model.lastModelName {
                    Divider()
                    Text(MeetingCopy.lastUsed(last))
                }
            } label: {
                Text(name)
            }
            .settingsMenu()
        }

        private var groups: [ModelMenuGroup<ModelRef?>] {
            switch model.scope {
            case .transcript: model.speechModels.menuGroups { ModelRef(provider: $0.provider, model: $0.model) }
            case .summary: model.summaryModels.menuGroups { ModelRef(provider: $0.provider, model: $0.modelId) }
            }
        }

        private var languages: some View {
            let chosen = PersonalizationWords.chosen(model.languages)
            return Menu(chosen) {
                ForEach(model.languages) { language in
                    Toggle(
                        PersonalizationWords.language(language.code),
                        isOn: Binding(get: { language.spoken }, set: { _ in model.toggleLanguage(language.code) }))
                }
            }
            .menuStyle(.button)
            .settingsMenu()
            .accessibilityLabel(MeetingCopy.languages)
            .accessibilityValue(chosen)
        }

        /// The names, edited in a popover; one left typed as it closes is added.
        private var names: some View {
            SettingsPopover(
                MeetingCopy.names, value: MeetingCopy.nameList(model.names),
                onClose: { model.addName(model.search.typed) }
            ) {
                NameField(prompt: MeetingCopy.addName, search: model.search, taken: model.names)
                    .onSubmit { model.addName(model.search.typed) }
                if !model.names.isEmpty {
                    FlowLayout {
                        ForEach(model.names, id: \.self) { name in
                            ContextChip(name, systemImage: "character.cursor.ibeam") { model.removeName(name) }
                        }
                    }
                }
                Text(MeetingCopy.namesUse(model.scope, model: model.speechModel))
                    .font(Typography.callout).foregroundStyle(Palette.secondaryText)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    #Preview("Redo meeting", traits: .sizeThatFitsLayout) {
        let client = MockClient.demo()
        if let meeting = client.demoMeeting {
            let model = RedoViewModel(client: client, meeting: meeting)
            RedoSheet(model: model, onCancel: {}, onRedo: {}).task { await model.load() }
        }
    }
#endif
