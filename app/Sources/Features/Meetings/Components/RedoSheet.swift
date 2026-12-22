import Client
import SwiftUI
import UI

/// Redo Meeting: what to do again, on which model, told which names, and what to change in the summary.
struct RedoSheet: View {
    @Bindable var model: RedoViewModel
    let onCancel: () -> Void
    let onRedo: () -> Void

    var body: some View {
        FormSheet(
            MeetingCopy.redoTitle, action: MeetingCopy.redo, canSubmit: model.canRun, isDirty: !model.note.isEmpty,
            onCancel: onCancel, onSubmit: onRedo
        ) {
            if model.canRetranscribe {
                SegmentedChoice(
                    MeetingCopy.redoTitle, selection: $model.scope,
                    options: [(.transcript, MeetingCopy.redoAll), (.summary, MeetingCopy.redoSummary)])
            }
            switch model.scope {
            case .transcript: speech
            case .summary: summary
            }
            names
            note
            Text(MeetingCopy.replaces(model.scope)).font(Typography.callout).foregroundStyle(Palette.secondaryText)
        }
        .task { await model.load() }
    }

    private var speech: some View {
        SettingsSection(footer: model.speechModel.map(MeetingCopy.audioGoes)) {
            if let last = model.lastModelName {
                SettingsRow(MeetingCopy.lastUsed) { SettingsValue(last) }
            }
            SettingsRow(MeetingCopy.transcription) {
                let name = model.speechModel?.label ?? MeetingCopy.chooseModel
                ModelMenu(title: MeetingCopy.transcription, value: name) {
                    ModelMenuItems(
                        selection: model.speech,
                        groups: model.speechModels.menuGroups { ModelRef(provider: $0.provider, model: $0.model) },
                        choose: { model.speech = $0 })
                } label: {
                    Text(name)
                }
                .settingsMenu()
            }
            if model.languages.count > 1 {
                SettingsRow(MeetingCopy.languages) { languages }
            }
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

    private var summary: some View {
        SettingsSection(footer: MeetingCopy.transcriptStays) {
            SettingsRow(MeetingCopy.summaryModel) {
                let name = model.summary.flatMap(model.summaryModels.choice)?.label ?? MeetingCopy.chooseModel
                ModelMenu(title: MeetingCopy.summaryModel, value: name) {
                    ModelMenuItems(
                        selection: model.summary,
                        groups: model.summaryModels.menuGroups { ModelRef(provider: $0.provider, model: $0.modelId) },
                        choose: { model.summary = $0 })
                } label: {
                    Text(name)
                }
                .settingsMenu()
            }
        }
    }

    private var names: some View {
        SettingsSection(
            MeetingCopy.names, footer: MeetingCopy.namesUse(model.scope, model: model.speechModel)
        ) {
            VStack(alignment: .leading, spacing: Spacing.small) {
                if !model.names.isEmpty {
                    FlowLayout {
                        ForEach(model.names, id: \.self) { name in
                            ContextChip(name, systemImage: "character.cursor.ibeam") { model.removeName(name) }
                        }
                    }
                }
                NameField(
                    prompt: MeetingCopy.addName, search: model.search, taken: model.names, addsNew: true,
                    choose: model.addName)
            }
            .padding(Spacing.medium)
        }
    }

    private var note: some View {
        SettingsSection(MeetingCopy.changeQuestion) {
            TextField(MeetingCopy.changeExample, text: $model.note, axis: .vertical)
                .lineLimit(3, reservesSpace: true)
                .textFieldStyle(.roundedBorder)
                .padding(Spacing.medium)
        }
    }
}

#Preview("Redo meeting", traits: .sizeThatFitsLayout) {
    let client = MockClient.demo()
    if let meeting = client.demoMeeting {
        RedoSheet(model: RedoViewModel(client: client, meeting: meeting), onCancel: {}, onRedo: {})
    }
}
