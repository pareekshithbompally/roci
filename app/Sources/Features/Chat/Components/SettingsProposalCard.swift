import Client
import SwiftUI
import UI

/// The settings a tool proposed to change, an MCP server among them: each old value beside the new, unticked to leave it
/// out; for a server, exactly what runs and the keys it needs, typed here and never sent to a model.
struct SettingsProposalCard: View {
    let proposal: Proposal
    let answer: ProposalAnswer?
    let place: ActionCardPlace
    let openSettings: (SettingsPane) -> Void
    let onAnswer: (_ approved: Bool, _ edits: ProposalEdits) -> Void
    let onUndo: () -> Void
    @State private var edits = ProposalEdits()

    private var changes: [SettingChange] { proposal.settings }
    private var isWaiting: Bool { proposal.decision == .proposed }
    /// The server on the card, when that is all it is about.
    private var server: SettingChange? { changes.count == 1 ? changes.first { $0.section == "mcp_servers" } : nil }

    var body: some View {
        ActionCard(
            title, glyph: .symbol(server == nil ? "gearshape" : ToolCallTitle.mcpSymbol), outcome: outcome,
            isWorking: answer == .saving, place: place, onUndo: canUndo ? onUndo : nil,
            onOpen: proposal.decision == .committed ? { openSettings(pane) } : nil
        ) {
            CappedScroll(maxHeight: Layout.toolOutputMaxHeight) {
                VStack(alignment: .leading, spacing: Spacing.small) {
                    ForEach(Array(changes.enumerated()), id: \.offset) { place, change in
                        if isWaiting || !change.leftOut { row(change, at: place) }
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            if isWaiting { keys }
        } choices: {
            if isWaiting {
                Button(String(localized: "Not Now")) { onAnswer(false, ProposalEdits()) }
                Button(confirm) { onAnswer(true, edits) }
                    .buttonStyle(.borderedProminent)
                    .disabled(!canApply)
            }
        }
    }

    /// A change: its setting, then the old value and the new, or what a server runs.
    private func row(_ change: SettingChange, at place: Int) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: Spacing.small) {
            if isWaiting, changes.count > 1 {
                Toggle(change.label, isOn: ticked(place)).labelsHidden().toggleStyle(.checkbox)
            }
            VStack(alignment: .leading, spacing: Spacing.hairline) {
                if changes.count > 1 { Text(change.label).font(Typography.callout) }
                if let runs = change.runs {
                    Text(runs).font(Typography.caption.monospaced()).textSelection(.enabled)
                    if isWaiting {
                        Text(SettingsProposalWords.warning(runs)).font(Typography.caption)
                            .foregroundStyle(Palette.secondaryText)
                    }
                } else {
                    values(of: change).font(Typography.callout).foregroundStyle(Palette.secondaryText)
                }
            }
        }
    }

    private func values(of change: SettingChange) -> Text {
        let after = Text(change.after ?? String(localized: "Removed")).foregroundStyle(Palette.primaryText)
        guard let before = change.before else { return after }
        return Text("\(Text(before).strikethrough()) → \(after)")
    }

    /// The keys the servers need: a field for each that isn't already here.
    @ViewBuilder private var keys: some View {
        ForEach(needed, id: \.name) { key in
            if key.held {
                Text("\(key.name) is filled in, and not shown to the model")
                    .font(Typography.caption).foregroundStyle(Palette.secondaryText)
            } else {
                SecureField(
                    key.name, text: Binding(get: { edits.keys[key.name] ?? "" }, set: { edits.keys[key.name] = $0 })
                )
                .textFieldStyle(.roundedBorder)
                .help(String(localized: "Kept with the server, never sent to a model"))
            }
        }
    }

    /// The keys of the servers still ticked, each once.
    private var needed: [SettingChange.NeededKey] {
        var seen: Set<String> = []
        return changes.enumerated().filter { !edits.leftOut.contains($0.offset) }.flatMap(\.element.needs)
            .filter { seen.insert($0.name).inserted }
    }

    private func ticked(_ place: Int) -> Binding<Bool> {
        Binding(
            get: { !edits.leftOut.contains(place) },
            set: { on in
                if on { edits.leftOut.remove(place) } else { edits.leftOut.insert(place) }
            })
    }

    private var canApply: Bool {
        edits.leftOut.count < changes.count
            && needed.allSatisfy { $0.held || edits.keys[$0.name]?.isEmpty == false }
    }

    private var canUndo: Bool {
        let kept = changes.filter { !$0.leftOut }
        return proposal.decision == .committed && !kept.isEmpty && kept.allSatisfy(\.canUndo)
    }

    private var title: String {
        changes.count == 1 ? changes[0].label : String(localized: "Change \(changes.count) Settings")
    }

    private var confirm: String {
        guard let server, server.runs != nil || server.after == nil else { return String(localized: "Apply") }
        if server.after == nil { return String(localized: "Remove Server") }
        return server.before == nil ? String(localized: "Add Server") : String(localized: "Change Server")
    }

    private var outcome: ActionOutcome? {
        switch proposal.decision {
        case .proposed: answer?.failure.map { .failed($0) }
        case .declined: .declined(String(localized: "Not changed"))
        case .undone: .declined(String(localized: "Put back"))
        case .committed: proposal.problem.map { .failed($0, canRetry: false) } ?? .done(done)
        }
    }

    private var done: String {
        if let server, server.runs != nil { return String(localized: "Connected") }
        let count = changes.count { !$0.leftOut }
        return count == 1 ? String(localized: "Changed") : String(localized: "\(count) settings changed")
    }

    /// Where the first change made is in Settings.
    private var pane: SettingsPane {
        SettingsProposalWords.pane(changes.first { !$0.leftOut }?.section ?? "")
    }
}

enum SettingsProposalWords {
    /// What approving a server means, by how it connects.
    static func warning(_ runs: String) -> String {
        runs.hasPrefix("http://") || runs.hasPrefix("https://")
            ? String(localized: "Connects to this address. Add it only if you trust it.")
            : String(localized: "Runs this program on your Mac. Add it only if you trust where it came from.")
    }

    /// The Settings pane a section of Rust's catalogue is in.
    static func pane(_ section: String) -> SettingsPane {
        switch section {
        case "default_models", "chat_tools": .defaultModels
        case "notifications": .notifications
        case "integrations": .integrations
        case "general": .general
        case "storage": .storage
        case "mcp_servers": .mcp
        default: .personalization
        }
    }
}

#Preview("Settings cards", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewWindowHeight)) {
    let tone = SettingChange(section: "personalization", label: "Reply Tone", before: "Default", after: "Friendly")
    let term = SettingChange(section: "vocabulary", label: "Vocabulary “Gemma”", after: "Jamma, JAMA")
    let server = SettingChange(
        section: "mcp_servers", label: "MCP Server “github”", after: "npx -y server-github",
        runs: "npx -y server-github", needs: [.init(name: "GITHUB_TOKEN", held: false)])
    VStack(spacing: Spacing.medium) {
        ForEach(
            [
                Proposal(kind: .settings, action: .update, text: "", settings: [tone, term]),
                Proposal(kind: .settings, action: .update, text: "", settings: [server]),
                Proposal(kind: .settings, action: .update, decision: .committed, text: "", settings: [tone, term]),
                Proposal(
                    kind: .settings, action: .update, decision: .committed, text: "", settings: [server],
                    problem: "npx: command not found"),
                Proposal(kind: .settings, action: .update, decision: .undone, text: "", settings: [tone]),
            ], id: \.self
        ) { ProposalCard(proposal: $0, answer: nil) { _, _ in } }
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
