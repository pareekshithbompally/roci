import Client
import SwiftUI
import UI

/// One skill: added, edited, or, for one of Roci's own, read.
struct SkillSheet: View {
    enum Target: Identifiable {
        case new
        case open(Skill)
        var id: String {
            switch self {
            case .new: "+new"
            case .open(let skill): skill.id
            }
        }
    }

    /// What was done to the skills before it closed.
    enum Outcome {
        case unchanged
        case added(Skill)
        case deleted(Skill)
    }

    let model: SkillsViewModel
    let target: Target
    /// Shows another skill in its place: the copy Duplicate made.
    let onOpen: (Skill) -> Void
    let onDone: (Outcome) -> Void
    @State private var name: String
    @State private var description: String
    @State private var instructions: String
    @State private var failure: String?
    @State private var deleting: Skill?

    init(
        model: SkillsViewModel, target: Target, onOpen: @escaping (Skill) -> Void,
        onDone: @escaping (Outcome) -> Void
    ) {
        self.model = model
        self.target = target
        self.onOpen = onOpen
        self.onDone = onDone
        let saved = Self.saved(target)
        _name = State(initialValue: saved.name)
        _description = State(initialValue: saved.description)
        _instructions = State(initialValue: saved.body)
    }

    private var existing: Skill? {
        if case .open(let skill) = target { return skill }
        return nil
    }

    /// The words the sheet starts from.
    private static func saved(_ target: Target) -> SkillText {
        switch target {
        case .new: SkillText(name: "", description: "", body: SkillsCopy.outline)
        case .open(let skill): SkillText(name: skill.name, description: skill.description, body: skill.body)
        }
    }

    var body: some View {
        if let existing, existing.source == .app {
            SkillReader(
                text: Self.saved(target), footnote: SkillsCopy.ownFootnote,
                leading: .init(String(localized: "Duplicate")) { duplicate(existing) }, failure: failure,
                onDone: { onDone(.unchanged) })
        } else {
            form
        }
    }

    private var form: some View {
        FormSheet(
            existing == nil ? String(localized: "Add Skill") : String(localized: "Edit Skill"),
            action: existing == nil ? String(localized: "Add") : String(localized: "Save"),
            canSubmit: canSave,
            isDirty: SkillText(name: name, description: description, body: instructions) != Self.saved(target),
            failure: failure,
            leading: existing.map { skill in
                .init(SharedCopy.deleteEllipsis, role: .destructive) { deleting = skill }
            },
            onCancel: { onDone(.unchanged) }, onSubmit: save
        ) {
            SheetField(String(localized: "Name")) {
                TextField(String(localized: "Customer Digest"), text: $name).textFieldStyle(.roundedBorder)
            }
            SheetField(
                SkillsCopy.whenLabel, footnote: String(localized: "Leave empty to use it only with @ or /.")
            ) {
                TextField(
                    String(localized: "What it does, and when chat should use it"), text: $description, axis: .vertical
                )
                .lineLimit(2, reservesSpace: true)
                .textFieldStyle(.roundedBorder)
            }
            SheetField(SkillsCopy.instructionsLabel) {
                SourceEditor(text: $instructions).frame(height: Layout.sheetEditorHeight)
            }
        }
        .deleteConfirmation(
            $deleting, title: SkillsCopy.deleteQuestion, message: { _ in SkillsCopy.deleteMessage }, delete: delete)
    }

    private var canSave: Bool {
        let isEmpty = { (text: String) in text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
        return !isEmpty(name) && !isEmpty(instructions) && instructions != SkillsCopy.outline
    }

    private func save() {
        let draft = SkillDraft(id: existing?.id, name: name, description: description, body: instructions)
        Task {
            guard existing == nil else {
                failure = await model.save(draft)
                if failure == nil { onDone(.unchanged) }
                return
            }
            let added = await model.add(draft)
            failure = added.failure
            if failure == nil { onDone(added.skill.map(Outcome.added) ?? .unchanged) }
        }
    }

    private func delete(_ skill: Skill) {
        Task {
            failure = await model.delete(skill)
            if failure == nil { onDone(.deleted(skill)) }
        }
    }

    private func duplicate(_ skill: Skill) {
        Task {
            let copy = await model.duplicate(skill)
            failure = copy.failure
            if let skill = copy.skill { onOpen(skill) }
        }
    }
}

/// A skill to read, not edit: one of Roci's own, or one chat proposes.
struct SkillReader: View {
    let text: SkillText
    var footnote: String?
    var leading: FormSheetButton?
    var failure: String?
    let onDone: () -> Void

    var body: some View {
        FormSheet(
            text.name, action: String(localized: "Done"), failure: failure, showsCancel: false, leading: leading,
            onCancel: onDone,
            onSubmit: onDone
        ) {
            Text(text.description.isEmpty ? SkillsCopy.slashOnly : text.description)
                .font(Typography.body)
                .foregroundStyle(Palette.primaryText)
                .fixedSize(horizontal: false, vertical: true)
            SheetField(SkillsCopy.instructionsLabel, footnote: footnote) {
                SourceText(text.body).frame(height: Layout.sheetListHeight)
            }
        }
    }
}
