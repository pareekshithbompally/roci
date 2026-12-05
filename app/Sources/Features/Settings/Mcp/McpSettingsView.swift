import Client
import SwiftUI
import UI

/// Settings › MCP Servers: Permissions, Limits, Add Server / Edit as JSON, and the servers (each opens its sheet).
struct McpSettingsView: View {
    @Bindable var model: McpViewModel
    let header: PaneHeader
    @State private var editing: ServerSheet?
    @State private var json: JsonSheet?

    /// Which server the sheet edits; nil name: a new one.
    struct ServerSheet: Identifiable {
        let name: String?
        var id: String { name ?? "+new" }
    }

    /// A JSON sheet: one server's (`server`), pasted servers (nil, not whole), or the whole config.
    struct JsonSheet: Identifiable {
        let server: String?
        let whole: Bool
        var id: String { whole ? "+all" : server ?? "+paste" }
    }

    var body: some View {
        SettingsPage(header: header, failure: model.saving.failure, isLoading: !model.saving.isLoaded) {
            SettingsSection(
                String(localized: "Permissions"),
                footer: String(
                    localized:
                        "When off, each tool asks before it runs. To trust one server, turn on Always Allow on its page."
                )
            ) {
                SettingsRow(String(localized: "Run tools without asking")) {
                    Toggle(
                        String(localized: "Run tools without asking"),
                        isOn: .saving(model.settings.allowAllTools, model.setAllowAllTools)
                    )
                    .settingsSwitch()
                }
            }
            SettingsSection(
                String(localized: "Limits"),
                footer: String(
                    localized:
                        "A tool call stops at the timeout. After the max tool calls, chat stops using tools and answers. Longer tool output is cut."
                )
            ) {
                limitRow(
                    String(localized: "Tool timeout"), model.settings.toolTimeoutSeconds,
                    model.settings.toolTimeoutOptions, label: McpWords.timeout, save: model.setToolTimeout)
                limitRow(
                    String(localized: "Max tool calls per turn"), model.settings.maxToolCalls,
                    model.settings.maxToolCallsOptions, label: McpWords.calls, save: model.setMaxToolCalls)
                limitRow(
                    String(localized: "Max output"), model.settings.maxOutputChars, model.settings.maxOutputOptions,
                    label: McpWords.output, save: model.setMaxOutput)
            }
            SettingsSection {
                SettingsAction(String(localized: "Add Server")) { editing = ServerSheet(name: nil) }
                SettingsAction(String(localized: "Edit as JSON")) { json = JsonSheet(server: nil, whole: true) }
            }
            SettingsSection(
                String(localized: "Servers"),
                footer: String(localized: "Model Context Protocol servers give chat new tools.")
            ) {
                if model.settings.servers.isEmpty {
                    SettingsRow(String(localized: "No servers yet"))
                }
                ForEach(model.settings.servers) { server in serverRow(server) }
            }
        }
        .sheet(item: $editing) { sheet in
            McpServerSheet(
                model: model, name: sheet.name,
                openJson: { name in
                    editing = nil
                    json = JsonSheet(server: name, whole: false)
                }
            ) { editing = nil }
        }
        .sheet(item: $json) { sheet in
            McpJsonSheet(model: model, server: sheet.server, whole: sheet.whole) { json = nil }
        }
        .task { await model.load() }
    }

    private func serverRow(_ server: McpServerRow) -> some View {
        SettingsRow(
            server.name, detail: McpWords.describe(server, allowAll: model.settings.allowAllTools),
            glyph: .symbol("puzzlepiece.extension")
        ) {
            StatusBadge(McpWords.status(server.status), tone: McpWords.tone(server.status))
            Toggle(
                String(localized: "Enable \(server.name)"),
                isOn: .saving(server.active) { await model.setActive(server.name, on: $0) }
            )
            .settingsSwitch()
        }
        .contentShape(.rect)
        .onTapGesture { editing = ServerSheet(name: server.name) }
        .accessibilityAction(named: String(localized: "Edit")) { editing = ServerSheet(name: server.name) }
    }

    private func limitRow(
        _ title: String, _ value: Int, _ options: [Int], label: @escaping (Int) -> String,
        save: @escaping @MainActor (Int) async -> Void
    ) -> some View {
        SettingsRow(title) {
            Picker(title, selection: .saving(value, save)) {
                ForEach(options, id: \.self) { Text(label($0)).tag($0) }
            }
            .settingsMenu()
        }
    }
}

/// A position in a list being edited, so rows keep their identity while their text changes.
struct ListSlot: Identifiable, Hashable {
    let id: Int
}

/// Add MCP Server / Edit MCP Server.
struct McpServerSheet: View {
    let model: McpViewModel
    /// nil: a new server.
    let name: String?
    let openJson: (String?) -> Void
    let done: () -> Void
    @State private var newName = ""
    @State private var entry = McpServerEntry()
    @State private var trusted = false
    @State private var original: (String, McpServerEntry, Bool)?
    @State private var busy = false
    @State private var failure: String?
    @State private var confirmingScreens = false
    @State private var confirmingDelete = false

    private var isDirty: Bool {
        guard let original else { return !newName.isEmpty || entry != McpServerEntry() }
        return original.0 != newName || original.1 != entry || original.2 != trusted
    }

    private var canSave: Bool {
        let named = !newName.trimmingCharacters(in: .whitespaces).isEmpty
        let reached =
            entry.transport == .stdio
            ? !entry.command.trimmingCharacters(in: .whitespaces).isEmpty
            : !entry.url.trimmingCharacters(in: .whitespaces).isEmpty
        return named && reached
    }

    var body: some View {
        FormSheet(
            name == nil ? String(localized: "Add MCP Server") : String(localized: "Edit MCP Server"),
            action: String(localized: "Save"), busyAction: String(localized: "Connecting…"), isBusy: busy,
            canSubmit: canSave, isDirty: isDirty, failure: failure, onCancel: done, onSubmit: save
        ) {
            ScrollView {
                VStack(alignment: .leading, spacing: Layout.sectionGap) {
                    SettingsSection(String(localized: "Server")) {
                        SettingsRow(String(localized: "Name")) {
                            TextField(String(localized: "Name"), text: $newName)
                                .textFieldStyle(.roundedBorder)
                                .frame(width: Layout.settingsField)
                        }
                        SettingsRow(String(localized: "Transport")) {
                            SegmentedChoice(
                                String(localized: "Transport"), selection: $entry.transport,
                                options: [
                                    (.stdio, String(localized: "Command")), (.http, "HTTP"), (.sse, "SSE"),
                                ])
                        }
                    }
                    connection
                    options
                    SettingsSection {
                        SettingsAction(
                            name == nil ? String(localized: "Paste JSON") : String(localized: "Edit as JSON")
                        ) { openJson(name) }
                        if name != nil {
                            SettingsAction(String(localized: "Delete Server…"), role: .destructive) {
                                confirmingDelete = true
                            }
                        }
                    }
                }
            }
            .frame(height: Layout.sheetListHeight * 1.6)
        }
        .confirmationDialog(
            String(localized: "Allow advanced screens for \(newName)?"), isPresented: $confirmingScreens,
            titleVisibility: .visible
        ) {
            Button(String(localized: "Allow")) { entry.allowScreenCode = true }
        } message: {
            Text(
                "Some screens, like 3D maps, run code they write as they go. This lets this server's screens do that. They still can't reach Roci, your files, or any website the server didn't list. Only turn this on for servers you trust."
            )
        }
        .confirmationDialog(
            String(localized: "Delete \"\(name ?? "")\"?"), isPresented: $confirmingDelete, titleVisibility: .visible
        ) {
            Button(String(localized: "Delete"), role: .destructive) {
                Task {
                    if let name { await model.delete(name) }
                    done()
                }
            }
        } message: {
            Text("The server is disconnected and its configuration removed.")
        }
        .onAppear(perform: fill)
    }

    @ViewBuilder private var connection: some View {
        if entry.transport == .stdio {
            SettingsSection(String(localized: "Connection")) {
                SettingsRow(String(localized: "Command")) {
                    TextField("npx", text: $entry.command)
                        .textFieldStyle(.roundedBorder)
                        .frame(width: Layout.settingsField)
                }
            }
            textList(
                String(localized: "Arguments"), values: $entry.args, empty: String(localized: "No arguments"),
                add: String(localized: "Add Argument"), remove: String(localized: "Delete Argument"),
                placeholder: String(localized: "Argument"))
            pairList(
                String(localized: "Environment"), pairs: $entry.env, empty: String(localized: "No variables"),
                add: String(localized: "Add Variable"), remove: String(localized: "Delete Variable"),
                placeholder: String(localized: "Variable"))
        } else {
            SettingsSection(String(localized: "Connection")) {
                SettingsRow(String(localized: "URL")) {
                    TextField("https://", text: $entry.url)
                        .textFieldStyle(.roundedBorder)
                        .frame(width: Layout.settingsField)
                }
            }
            pairList(
                String(localized: "Headers"), pairs: $entry.headers, empty: String(localized: "No headers"),
                add: String(localized: "Add Header"), remove: String(localized: "Delete Header"),
                placeholder: String(localized: "Header"))
        }
    }

    private var options: some View {
        SettingsSection(String(localized: "Options")) {
            if entry.transport != .stdio {
                SettingsRow(String(localized: "Connect Timeout")) {
                    Picker(String(localized: "Connect Timeout"), selection: $entry.timeout) {
                        Text("Default").tag(Int?.none)
                        ForEach(model.settings.connectTimeoutOptions, id: \.self) {
                            Text(McpWords.timeout($0)).tag(Int?.some($0))
                        }
                    }
                    .settingsMenu()
                }
            }
            SettingsRow(String(localized: "Always Allow")) {
                Toggle(String(localized: "Always Allow"), isOn: $trusted)
                    .settingsSwitch()
                    .disabled(model.settings.allowAllTools)
            }
            SettingsRow(String(localized: "Allow Advanced Screens")) {
                Toggle(
                    String(localized: "Allow Advanced Screens"),
                    isOn: Binding(
                        get: { entry.allowScreenCode },
                        set: { on in if on { confirmingScreens = true } else { entry.allowScreenCode = false } })
                )
                .settingsSwitch()
            }
        }
    }

    /// Arguments: one text field per value, + / −.
    private func textList(
        _ title: String, values: Binding<[String]>, empty: String, add: String, remove: String, placeholder: String
    ) -> some View {
        EditableList(
            title, items: values.wrappedValue.indices.map(ListSlot.init), emptyText: empty, addHelp: add,
            removeHelp: remove, onAdd: { values.wrappedValue.append("") },
            onRemove: { values.wrappedValue.remove(at: $0.id) }, onOpen: { _ in }
        ) { slot in
            TextField(placeholder, text: values[slot.id])
                .textFieldStyle(.roundedBorder)
                .padding(.horizontal, Spacing.medium)
                .padding(.vertical, Spacing.xSmall)
        }
    }

    /// Environment, headers: a name and a hidden value per row, + / −.
    private func pairList(
        _ title: String, pairs: Binding<[McpPair]>, empty: String, add: String, remove: String, placeholder: String
    ) -> some View {
        EditableList(
            title, items: pairs.wrappedValue.indices.map(ListSlot.init), emptyText: empty, addHelp: add,
            removeHelp: remove, onAdd: { pairs.wrappedValue.append(McpPair(name: "", value: "")) },
            onRemove: { pairs.wrappedValue.remove(at: $0.id) }, onOpen: { _ in }
        ) { slot in
            HStack(spacing: Spacing.small) {
                TextField(placeholder, text: pairs[slot.id].name)
                    .textFieldStyle(.roundedBorder)
                SecureField(String(localized: "Value"), text: pairs[slot.id].value)
                    .textFieldStyle(.roundedBorder)
            }
            .padding(.horizontal, Spacing.medium)
            .padding(.vertical, Spacing.xSmall)
        }
    }

    private func fill() {
        guard let name, let row = model.row(name) else { return }
        newName = row.name
        entry = row.entry
        trusted = row.trusted
        original = (row.name, row.entry, row.trusted)
    }

    private func save() {
        busy = true
        var cleaned = entry
        cleaned.args = cleaned.args.filter { !$0.trimmingCharacters(in: .whitespaces).isEmpty }
        cleaned.env = cleaned.env.filter { !$0.name.trimmingCharacters(in: .whitespaces).isEmpty }
        cleaned.headers = cleaned.headers.filter { !$0.name.trimmingCharacters(in: .whitespaces).isEmpty }
        Task {
            // A save or start failure stays in the sheet (the server is saved off), so it can be fixed here.
            failure = await model.save(
                name: newName.trimmingCharacters(in: .whitespaces), previous: name, entry: cleaned, trusted: trusted)
            busy = false
            if failure == nil { done() }
        }
    }
}

/// A JSON sheet: one server's, pasted servers, or the whole config.
struct McpJsonSheet: View {
    let model: McpViewModel
    let server: String?
    let whole: Bool
    let done: () -> Void
    @State private var text = ""
    @State private var loaded = ""
    @State private var failure: String?
    @State private var busy = false

    var body: some View {
        FormSheet(
            whole
                ? String(localized: "Edit all MCP servers as JSON")
                : server == nil ? String(localized: "Paste JSON") : String(localized: "Edit as JSON"),
            action: String(localized: "Save"), busyAction: String(localized: "Connecting…"), isBusy: busy,
            canSubmit: !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty, isDirty: text != loaded,
            failure: failure, onCancel: done, onSubmit: save
        ) {
            TextEditor(text: $text)
                .font(Typography.monospaced)
                .scrollContentBackground(.hidden)
                .padding(Spacing.small)
                .background(Palette.raised, in: .rect(cornerRadius: Radius.card))
                .frame(height: Layout.sheetListHeight)
                .overlay(alignment: .topLeading) {
                    if text.isEmpty {
                        Text(verbatim: #"{ "server-name": { "type": "http", "url": "https://…" } }"#)
                            .font(Typography.monospaced)
                            .foregroundStyle(Palette.tertiaryText)
                            .padding(Spacing.medium)
                            .allowsHitTesting(false)
                    }
                }
        }
        .task {
            if whole {
                loaded = await model.configJson()
            } else if let server {
                loaded = await model.serverJson(server)
            }
            text = loaded
        }
    }

    private func save() {
        busy = true
        Task {
            failure = await model.saveJson(text, replacing: server, whole: whole)
            busy = false
            if failure == nil { done() }
        }
    }
}
