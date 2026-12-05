import Client
import SwiftUI
import UI

/// Settings › Personalization: Prompts, Saved Prompts, Memory, Vocabulary, Model Tuning.
struct PersonalizationSettingsView: View {
    @Bindable var model: PersonalizationViewModel
    let header: PaneHeader

    var body: some View {
        SettingsPage(header: header, failure: model.saving.failure, isLoading: !model.saving.isLoaded) {
            SettingsSection(
                footer: String(localized: "Kept on this device; a model sees it only as part of a request.")
            ) {
                SettingsLink(
                    String(localized: "Prompts"), glyph: .symbol("text.bubble"),
                    value: PersonalizationViewModel.Route.prompts)
                SettingsLink(
                    String(localized: "Saved Prompts"), glyph: .symbol("bookmark"),
                    value: PersonalizationViewModel.Route.savedPrompts)
                SettingsLink(
                    String(localized: "Memory"), glyph: .symbol("brain"),
                    value: PersonalizationViewModel.Route.memory)
                SettingsLink(
                    String(localized: "Vocabulary"), glyph: .symbol("textformat"),
                    value: PersonalizationViewModel.Route.vocabulary
                ) {
                    let count = model.settings.vocabulary.count
                    if count > 0 {
                        SettingsValue(count == 1 ? String(localized: "1 term") : String(localized: "\(count) terms"))
                    }
                }
                SettingsLink(
                    String(localized: "Model Tuning"), glyph: .symbol("slider.horizontal.3"),
                    value: PersonalizationViewModel.Route.modelTuning)
            }
        }
        .navigationDestination(for: PersonalizationViewModel.Route.self) { route in
            switch route {
            case .prompts: PromptsView(model: model)
            case .savedPrompts: SavedPromptsView(model: model)
            case .memory: MemoryView(model: model)
            case .vocabulary: VocabularyView(model: model)
            case .modelTuning: ModelTuningView(model: model)
            }
        }
        .task { await model.load() }
    }
}

// MARK: Prompts

struct PromptsView: View {
    let model: PersonalizationViewModel
    @State private var editing: PromptTemplate?
    @State private var showingPrompt = false

    var body: some View {
        let s = model.settings
        SettingsPage(String(localized: "Prompts"), failure: model.saving.failure) {
            SettingsSection(
                String(localized: "About You"),
                footer: String(
                    localized:
                        "Roci uses this in chat and summaries, so it can tell who “You” is and what matters to you.")
            ) {
                SettingsRow(String(localized: "Name")) {
                    CommitField(String(localized: "What Roci calls you"), text: s.name) { name in
                        Task { await model.change(.setName(name)) }
                    }
                    .frame(width: Layout.settingsField)
                }
                SettingsRow(String(localized: "Your Work")) {
                    CommitField(String(localized: "Your role, your team, what you work on"), text: s.about, lines: 3) {
                        about in Task { await model.change(.setAbout(about)) }
                    }
                    .frame(width: Layout.settingsField)
                }
            }
            SettingsSection(
                String(localized: "Responses"),
                footer: s.styleEdited
                    ? String(localized: "Your edited Chat Answer Style is in use.")
                    : String(localized: "How chat answers read, with any model.")
            ) {
                SettingsRow(String(localized: "Length")) {
                    SegmentedChoice(
                        String(localized: "Length"),
                        selection: .saving(s.length) { await model.change(.setLength($0)) },
                        options: ResponseLength.allCases.map { ($0, PersonalizationWords.length($0)) })
                }
                SettingsRow(String(localized: "Tone")) {
                    SegmentedChoice(
                        String(localized: "Tone"), selection: .saving(s.tone) { await model.change(.setTone($0)) },
                        options: ResponseTone.allCases.map { ($0, PersonalizationWords.tone($0)) })
                }
                SettingsRow(String(localized: "Formatting")) {
                    SegmentedChoice(
                        String(localized: "Formatting"),
                        selection: .saving(s.format) { await model.change(.setFormat($0)) },
                        options: ResponseFormat.allCases.map { ($0, PersonalizationWords.format($0)) })
                }
            }
            .disabled(s.styleEdited)
            SettingsSection(
                footer: String(localized: "Roci follows these in every chat, unless they conflict with its own rules.")
            ) {
                SettingsRow(String(localized: "Custom Instructions")) {
                    CommitField(
                        String(localized: "For example: Use metric units. Explain technical terms briefly."),
                        text: s.customInstructions, lines: 5
                    ) { text in Task { await model.change(.setCustomInstructions(text)) } }
                    .frame(width: Layout.settingsField)
                }
            }
            SettingsSection(
                String(localized: "Prompt Templates"),
                footer: String(
                    localized:
                        "Rewrite the instructions Roci gives a model for each task. Reset to Default restores Roci’s text."
                )
            ) {
                ForEach(s.templates) { template in
                    Button {
                        editing = template
                    } label: {
                        SettingsRow(PersonalizationWords.template(template.id)) {
                            if template.edited { SettingsValue(String(localized: "Edited")) }
                            Chevron()
                        }
                        .contentShape(.rect)
                    }
                    .buttonStyle(.plain)
                }
            }
            SettingsSection {
                SettingsAction(String(localized: "View System Prompt…")) { showingPrompt = true }
            }
        }
        .sheet(item: $editing) { template in
            TemplateSheet(model: model, template: template) { editing = nil }
        }
        .sheet(isPresented: $showingPrompt) {
            SystemPromptSheet(model: model) { showingPrompt = false }
        }
    }
}

struct TemplateSheet: View {
    let model: PersonalizationViewModel
    let template: PromptTemplate
    let done: () -> Void
    @State private var text = ""
    @State private var failure: String?

    var body: some View {
        FormSheet(
            String(localized: "Edit \(PersonalizationWords.template(template.id))"), action: String(localized: "Save"),
            canSubmit: !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty, isDirty: text != template.text,
            failure: failure, onCancel: done, onSubmit: save
        ) {
            TextEditor(text: $text)
                .font(Typography.monospaced)
                .scrollContentBackground(.hidden)
                .padding(Spacing.small)
                .background(Palette.raised, in: .rect(cornerRadius: Radius.card))
                .frame(height: Layout.sheetListHeight)
            SettingsAction(String(localized: "Reset to Default")) { text = template.defaultText }
                .disabled(text == template.defaultText)
        }
        .onAppear { text = template.text }
    }

    private func save() {
        Task {
            failure = await model.change(.setTemplate(template.id, text: text))
            if failure == nil { done() }
        }
    }
}

struct SystemPromptSheet: View {
    let model: PersonalizationViewModel
    let done: () -> Void
    @State private var text = ""

    var body: some View {
        FormSheet(String(localized: "System Prompt"), action: String(localized: "Done"), onCancel: done, onSubmit: done)
        {
            Text(
                "Sent to the chat model with every message: Roci’s instructions, with yours added. Shown with your selected tools."
            )
            .font(Typography.callout)
            .foregroundStyle(Palette.secondaryText)
            ScrollView {
                Text(text)
                    .font(Typography.monospaced)
                    .textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .loading(text.isEmpty)
            }
            .padding(Spacing.small)
            .background(Palette.raised, in: .rect(cornerRadius: Radius.card))
            .frame(height: Layout.sheetListHeight)
        }
        .task { text = await model.systemPrompt() }
    }
}

// MARK: Saved Prompts

struct SavedPromptsView: View {
    let model: PersonalizationViewModel
    @State private var editing: SavedPromptSheet.Target?

    var body: some View {
        SettingsPage(String(localized: "Saved Prompts"), failure: model.saving.failure) {
            EditableList(
                String(localized: "Saved Prompts"),
                footer: String(
                    localized: "Type / in the chat box to use one. It fills the chat box, ready to edit or send."),
                items: model.settings.savedPrompts, searchPrompt: String(localized: "Search Prompts"),
                emptyText: String(localized: "No saved prompts yet. Click + to add one."),
                addHelp: String(localized: "Add Prompt"), removeHelp: String(localized: "Delete Prompt"),
                matches: { p, q in
                    p.name.localizedCaseInsensitiveContains(q) || p.prompt.localizedCaseInsensitiveContains(q)
                },
                onAdd: { editing = .new },
                onRemove: { p in Task { await model.change(.deletePrompt(p.id)) } },
                onOpen: { editing = .edit($0) }
            ) {
                TableColumn(String(localized: "Name"), value: \.name).width(
                    min: Layout.nameColumn.min, ideal: Layout.nameColumn.ideal)
                TableColumn(String(localized: "Prompt")) { Text($0.prompt).lineLimit(1) }
            }
        }
        .sheet(item: $editing) { target in
            SavedPromptSheet(model: model, target: target) { editing = nil }
        }
    }
}

struct SavedPromptSheet: View {
    enum Target: Identifiable {
        case new
        case edit(SavedPrompt)
        var id: String {
            switch self {
            case .new: "+new"
            case .edit(let p): p.id
            }
        }
    }

    let model: PersonalizationViewModel
    let target: Target
    let done: () -> Void
    @State private var name = ""
    @State private var prompt = ""
    @State private var failure: String?

    private var existing: SavedPrompt? {
        if case .edit(let p) = target { return p }
        return nil
    }

    var body: some View {
        FormSheet(
            existing == nil ? String(localized: "Add Prompt") : String(localized: "Edit Prompt"),
            action: String(localized: "Save"),
            canSubmit: !name.trimmingCharacters(in: .whitespaces).isEmpty
                && !prompt.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
            isDirty: name != (existing?.name ?? "") || prompt != (existing?.prompt ?? ""), failure: failure,
            onCancel: done, onSubmit: save
        ) {
            TextField(String(localized: "Weekly status update"), text: $name).textFieldStyle(.roundedBorder)
            TextField(
                String(localized: "Write my weekly status update from this week’s meetings and to-dos."),
                text: $prompt, axis: .vertical
            )
            .lineLimit(6, reservesSpace: true)
            .textFieldStyle(.roundedBorder)
        }
        .onAppear {
            name = existing?.name ?? ""
            prompt = existing?.prompt ?? ""
        }
    }

    private func save() {
        Task {
            failure = await model.change(.savePrompt(id: existing?.id, name: name, prompt: prompt))
            if failure == nil { done() }
        }
    }
}

// MARK: Memory

struct MemoryView: View {
    let model: PersonalizationViewModel
    @State private var view = 0
    @State private var editing: MemorySheet.Target?
    @State private var confirmingDeleteAll = false

    var body: some View {
        SettingsPage(String(localized: "Memory"), failure: model.saving.failure) {
            SettingsSection(
                footer: String(
                    localized:
                        "Roci uses what it knows about you in every chat, and may suggest something to remember. Nothing is saved until you approve it."
                )
            ) {
                SettingsRow(String(localized: "Use Memory")) {
                    Toggle(
                        String(localized: "Use Memory"),
                        isOn: .saving(model.settings.memoryEnabled) { await model.change(.setMemoryEnabled($0)) }
                    )
                    .settingsSwitch()
                }
            }
            SegmentedChoice(
                String(localized: "View"), selection: $view,
                options: [(0, String(localized: "List")), (1, String(localized: "Graph"))])
            if view == 0 { list } else { graph }
        }
        .sheet(item: $editing) { target in MemorySheet(model: model, target: target) { editing = nil } }
        .confirmationDialog(
            String(localized: "Delete All Memories?"), isPresented: $confirmingDeleteAll, titleVisibility: .visible
        ) {
            Button(String(localized: "Delete All"), role: .destructive) { Task { await model.deleteAllMemories() } }
        } message: {
            Text("Roci forgets everything it knows about you. This can’t be undone.")
        }
    }

    private var list: some View {
        VStack(alignment: .leading, spacing: Layout.sectionGap) {
            EditableList(
                String(localized: "Saved Memories"),
                footer: String(
                    localized:
                        "Kept on this device. Chat models read them in the system prompt, and coding agents you connect to Roci can look them up."
                ),
                items: model.memories.memories.sorted { $0.updatedAt > $1.updatedAt },
                searchPrompt: String(localized: "Search Memories"),
                emptyText: String(localized: "No memories yet. Click + to add one."),
                addHelp: String(localized: "Add Memory"), removeHelp: String(localized: "Delete Memory"),
                matches: { m, q in m.text.localizedCaseInsensitiveContains(q) },
                onAdd: { editing = .new },
                onRemove: { m in Task { await model.deleteMemory(m.id) } },
                onOpen: { editing = .edit($0) }
            ) {
                TableColumn(String(localized: "Memory")) { memory in
                    HStack(spacing: Spacing.compact) {
                        if memory.pinned {
                            Image(systemName: "pin.fill")
                                .foregroundStyle(Palette.secondaryText)
                                .accessibilityLabel(String(localized: "Pinned"))
                        }
                        Text(memory.text).lineLimit(1)
                    }
                }
                TableColumn(String(localized: "About")) { Text(PersonalizationWords.about(model.entity(of: $0))) }
                    .width(min: Layout.labelColumn.min, ideal: Layout.labelColumn.ideal)
                TableColumn(String(localized: "Updated")) {
                    Text($0.updatedAt.formatted(.relative(presentation: .named)))
                        .foregroundStyle(Palette.secondaryText)
                }
                .width(min: Layout.dateColumn.min, ideal: Layout.dateColumn.ideal)
            }
            if !model.memories.memories.isEmpty {
                SettingsSection {
                    SettingsAction(String(localized: "Delete All Memories…"), role: .destructive) {
                        confirmingDeleteAll = true
                    }
                }
            }
        }
    }

    /// The memories by what they're about: you, then each person, organization, project, event and topic.
    private var graph: some View {
        let groups = Dictionary(grouping: model.memories.memories) { $0.entityId ?? "" }
        let keys = groups.keys.sorted { a, b in
            a.isEmpty
                || (!b.isEmpty
                    && (model.memories.entities.first { $0.id == a }?.name ?? "")
                        < (model.memories.entities.first { $0.id == b }?.name ?? ""))
        }
        return VStack(alignment: .leading, spacing: Layout.sectionGap) {
            if keys.isEmpty {
                SettingsSection { SettingsRow(String(localized: "No memories yet. Click + to add one.")) }
            }
            ForEach(keys, id: \.self) { key in
                let entity = model.memories.entities.first { $0.id == key }
                SettingsSection(PersonalizationWords.about(entity)) {
                    ForEach(groups[key] ?? []) { memory in
                        SettingsRow(memory.text).lineLimit(2)
                    }
                }
            }
        }
    }
}

struct MemorySheet: View {
    enum Target: Identifiable {
        case new
        case edit(Memory)
        var id: String {
            switch self {
            case .new: "+new"
            case .edit(let m): m.id
            }
        }
    }

    /// What a memory can be about.
    private static let kinds = ["you", "person", "organization", "project", "event", "topic"]

    let model: PersonalizationViewModel
    let target: Target
    let done: () -> Void
    @State private var text = ""
    @State private var kind = "you"
    @State private var name = ""
    @State private var pinned = false
    @State private var failure: String?

    private var existing: Memory? {
        if case .edit(let m) = target { return m }
        return nil
    }

    var body: some View {
        FormSheet(
            existing == nil ? String(localized: "Add Memory") : String(localized: "Edit Memory"),
            action: String(localized: "Save"),
            canSubmit: !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                && (kind == "you" || !name.trimmingCharacters(in: .whitespaces).isEmpty),
            isDirty: text != (existing?.text ?? "") || pinned != (existing?.pinned ?? false) || kind != savedKind
                || name != savedName, failure: failure, onCancel: done, onSubmit: save
        ) {
            TextField(String(localized: "For example: I lead the payments team."), text: $text, axis: .vertical)
                .lineLimit(3, reservesSpace: true)
                .textFieldStyle(.roundedBorder)
            Picker(String(localized: "About"), selection: $kind) {
                Text("You").tag("you")
                ForEach(model.memories.entityKinds, id: \.self) { Text(PersonalizationWords.kind($0)).tag($0) }
            }
            if kind != "you" {
                TextField("Priya Raman", text: $name).textFieldStyle(.roundedBorder)
            }
            Toggle(String(localized: "Pinned"), isOn: $pinned).settingsSwitch()
        }
        .onAppear {
            guard let existing else { return }
            text = existing.text
            pinned = existing.pinned
            if let entity = model.entity(of: existing) {
                kind = entity.entityType
                name = entity.name
            }
        }
    }

    /// What the memory is about as saved: "you", or its entity's kind and name.
    private var savedKind: String { existing.flatMap { model.entity(of: $0)?.entityType } ?? "you" }
    private var savedName: String { existing.flatMap { model.entity(of: $0)?.name } ?? "" }

    /// Closes only once saved; a failed save keeps the sheet and what was typed.
    private func save() {
        let about = kind == "you" ? nil : EntityRef(name: name.trimmingCharacters(in: .whitespaces), entityType: kind)
        let input = MemoryInput(
            id: existing?.id, text: text.trimmingCharacters(in: .whitespacesAndNewlines),
            source: existing?.source ?? "you", about: about, pinned: pinned)
        Task {
            failure = await model.saveMemory(input)
            if failure == nil { done() }
        }
    }
}

// MARK: Vocabulary

struct VocabularyView: View {
    let model: PersonalizationViewModel
    @State private var editing: TermSheet.Target?

    var body: some View {
        let s = model.settings
        SettingsPage(String(localized: "Vocabulary"), failure: model.saving.failure) {
            SettingsSection(String(localized: "Recognition"), footer: recognitionFooter) {
                if !s.spokenLanguages.isEmpty {
                    SettingsRow(String(localized: "Spoken Language")) {
                        Picker(
                            String(localized: "Spoken Language"),
                            selection: .saving(s.spokenLanguage) { await model.change(.setSpokenLanguage($0)) }
                        ) {
                            Text("Automatic (\(Self.name(of: Locale.current.identifier)))").tag(String?.none)
                            ForEach(s.spokenLanguages.sorted { Self.name(of: $0) < Self.name(of: $1) }, id: \.self) {
                                Text(Self.name(of: $0)).tag(String?.some($0))
                            }
                        }
                        .settingsMenu()
                    }
                }
                SettingsRow(String(localized: "Recognition Boost")) {
                    SegmentedChoice(
                        String(localized: "Recognition Boost"),
                        selection: .saving(s.recognitionBoost) { await model.change(.setRecognitionBoost($0)) },
                        options: RecognitionBoost.allCases.map { ($0, PersonalizationWords.boost($0)) })
                }
            }
            EditableList(
                String(localized: "Custom Vocabulary"),
                footer: String(
                    localized:
                        "Names and terms Roci should spell your way in transcripts, notes, summaries and chat. When the list is long, Roci uses the terms added first."
                ),
                items: s.vocabulary, searchPrompt: String(localized: "Search Terms"),
                emptyText: String(localized: "No terms yet. Click + to add one."),
                addHelp: String(localized: "Add Term"), removeHelp: String(localized: "Remove Term"),
                matches: { t, q in t.term.localizedCaseInsensitiveContains(q) },
                onAdd: { editing = .new },
                onRemove: { t in Task { await model.change(.deleteTerm(t.term)) } },
                onOpen: { editing = .edit($0) }
            ) {
                TableColumn(String(localized: "Term"), value: \.term).width(
                    min: Layout.nameColumn.min, ideal: Layout.nameColumn.ideal)
                TableColumn(String(localized: "Sounds Like")) {
                    Text($0.soundsLike.joined(separator: ", ")).foregroundStyle(Palette.secondaryText).lineLimit(1)
                }
            }
        }
        .sheet(item: $editing) { target in TermSheet(model: model, target: target) { editing = nil } }
    }

    private var recognitionFooter: String {
        let boost = String(
            localized:
                "How strongly on-device speech recognition favours your terms. Stronger catches more names but can replace words that were said correctly."
        )
        guard let speechModel = model.settings.speechModel, !model.settings.spokenLanguages.isEmpty else {
            return boost
        }
        return String(localized: "\(speechModel) writes your transcripts in this language and its script.") + " "
            + boost
    }

    static func name(of code: String) -> String {
        Locale.current.localizedString(forIdentifier: code) ?? code
    }
}

struct TermSheet: View {
    enum Target: Identifiable {
        case new
        case edit(VocabularyTerm)
        var id: String {
            switch self {
            case .new: "+new"
            case .edit(let t): t.term
            }
        }
    }

    let model: PersonalizationViewModel
    let target: Target
    let done: () -> Void
    @State private var term = ""
    @State private var soundsLike = ""
    @State private var failure: String?

    private var existing: VocabularyTerm? {
        if case .edit(let t) = target { return t }
        return nil
    }

    var body: some View {
        FormSheet(
            existing == nil ? String(localized: "Add Term") : String(localized: "Edit Term"),
            action: existing == nil ? String(localized: "Add") : String(localized: "Save"),
            isDirty: term != (existing?.term ?? "")
                || soundsLike != (existing?.soundsLike.joined(separator: ", ") ?? ""), failure: failure,
            onCancel: done, onSubmit: save
        ) {
            SettingsSection(
                footer: String(
                    localized:
                        "Optional. Other spellings speech recognition writes for this term, usually noticed in past transcripts. Separate them with commas."
                )
            ) {
                SettingsRow(String(localized: "Term")) {
                    TextField("Context7", text: $term)
                        .textFieldStyle(.roundedBorder)
                        .frame(width: Layout.settingsField)
                        .accessibilityIdentifier("term-field")
                }
                SettingsRow(String(localized: "Sounds Like")) {
                    TextField("contact seven, contact7", text: $soundsLike)
                        .textFieldStyle(.roundedBorder)
                        .frame(width: Layout.settingsField)
                }
            }
            if let existing {
                SettingsAction(String(localized: "Delete Term"), role: .destructive) {
                    Task {
                        await model.change(.deleteTerm(existing.term))
                        done()
                    }
                }
            }
        }
        .onAppear {
            term = existing?.term ?? ""
            soundsLike = existing?.soundsLike.joined(separator: ", ") ?? ""
        }
    }

    private func save() {
        Task {
            failure = await model.change(.saveTerm(previous: existing?.term, term: term, soundsLike: soundsLike))
            if failure == nil { done() }
        }
    }
}
