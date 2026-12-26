#if os(macOS)
    import Client
    import SwiftUI
    import UI
    import UniformTypeIdentifiers

    /// Settings › Personalization › Skills: every skill, turned on or off, added, edited, imported and exported.
    struct SkillsView: View {
        @Bindable var model: SkillsViewModel
        @State private var editing: SkillSheet.Target?
        @State private var deleting: Skill?
        @State private var isChoosingFile = false

        var body: some View {
            SettingsPage(SkillsCopy.title, failure: model.saving.failure) { list }
                .sheet(item: $editing) { target in
                    SkillSheet(
                        model: model, target: target, onOpen: { editing = .open($0) }, onDone: { _ in editing = nil }
                    )
                    .id(target.id)
                }
                .sheet(item: $model.importing) { file in
                    SkillImportSheet(model: model, file: file) { model.importing = nil }
                }
                .deleteConfirmation(
                    $deleting, title: SkillsCopy.deleteQuestion, message: { _ in SkillsCopy.deleteMessage }
                ) { skill in Task { await model.delete(skill) } }
                .fileImporter(isPresented: $isChoosingFile, allowedContentTypes: [.plainText, .folder]) { result in
                    if case .success(let url) = result { Task { await model.readFile(url) } }
                }
                .fileExporter(
                    isPresented: Binding(
                        get: { model.exporting != nil }, set: { if !$0 { model.finishExport(failed: false) } }),
                    document: model.exporting?.file, contentType: model.exporting?.file.contentType ?? .plainText,
                    defaultFilename: model.exporting?.name
                ) { result in
                    if case .failure = result {
                        model.finishExport(failed: true)
                    } else {
                        model.finishExport(failed: false)
                    }
                }
                .task { await model.load() }
        }

        private var list: some View {
            EditableList(
                footer: String(
                    localized:
                        "Chat picks a skill when it fits, or name one with @ or / in the chat box. Roci’s own skills can be turned off, not deleted."
                ),
                items: model.skills, searchPrompt: String(localized: "Search Skills"),
                addHelp: String(localized: "Add Skill"), removeHelp: String(localized: "Delete Skill"),
                matches: { skill, words in
                    skill.name.localizedCaseInsensitiveContains(words)
                        || skill.description.localizedCaseInsensitiveContains(words)
                },
                canRemove: { $0.source == .user },
                action: PageAction(String(localized: "Import…")) { isChoosingFile = true },
                onAdd: { editing = .new }, onRemove: { deleting = $0 }, onOpen: { editing = .open($0) },
                menu: menu
            ) {
                TableColumn(String(localized: "Name"), value: \.name)
                    .width(min: Layout.nameColumn.min, ideal: Layout.nameColumn.ideal)
                TableColumn(String(localized: "When to Use It")) { skill in
                    TableDetail(skill.description.isEmpty ? SkillsCopy.slashOnly : skill.description)
                        .help(skill.description)
                }
                TableColumn(String(localized: "From")) { TableDetail(SkillsCopy.from($0.source)) }
                    .width(Layout.shortColumn)
                TableColumn(String(localized: "On")) { skill in
                    Toggle(
                        String(localized: "\(skill.name) on"),
                        isOn: .saving(skill.enabled) { await model.setEnabled(skill, $0) }
                    )
                    .toggleStyle(.tick)
                    .labelsHidden()
                }
                .width(Layout.checkColumn)
            }
        }

        @ViewBuilder private func menu(_ skill: Skill) -> some View {
            if skill.source == .user {
                ItemAction(String(localized: "Edit…"), systemImage: "pencil") { editing = .open(skill) }
            } else {
                ItemAction(String(localized: "Open"), systemImage: "arrow.up.forward") { editing = .open(skill) }
            }
            ItemAction(String(localized: "Duplicate"), systemImage: "plus.square.on.square") {
                Task { await model.duplicate(skill) }
            }
            ItemAction(String(localized: "Export…"), systemImage: "square.and.arrow.up") {
                Task { await model.export(skill) }
            }
            if skill.source == .user {
                Divider()
                DeleteAction { deleting = skill }
            }
        }
    }

    /// A chosen skill file before it is saved: what it does, and what of it is left out.
    private struct SkillImportSheet: View {
        let model: SkillsViewModel
        let file: SkillFile
        let onDone: () -> Void
        @State private var failure: String?

        var body: some View {
            FormSheet(
                String(localized: "Import “\(file.draft.name)”?"), action: String(localized: "Import"),
                failure: failure,
                onCancel: onDone, onSubmit: save
            ) {
                Text(file.draft.description.isEmpty ? SkillsCopy.slashOnly : file.draft.description)
                    .font(Typography.body)
                    .foregroundStyle(Palette.primaryText)
                    .fixedSize(horizontal: false, vertical: true)
                if let leftOut = SkillsCopy.leftOut(file) {
                    Notice(leftOut, systemImage: "exclamationmark.triangle", tone: .warning)
                }
            }
        }

        private func save() {
            Task {
                failure = await model.save(file.draft)
                if failure == nil { onDone() }
            }
        }
    }
#endif
