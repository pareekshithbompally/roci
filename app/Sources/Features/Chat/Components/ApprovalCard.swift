import Client
import SwiftUI
import UI

/// A to-do or memory the model proposes: the user edits it, saves it or says not now. Nothing is saved without them.
struct ApprovalCard: View {
    let request: ApprovalRequest
    let onAnswer: (_ approved: Bool, _ editedText: String?) -> Void
    @State private var editing = false
    @State private var text = ""

    var body: some View {
        if let proposal = request.proposal {
            GlassCard {
                VStack(alignment: .leading, spacing: Spacing.small) {
                    Label(heading(proposal), systemImage: proposal.kind == "memory" ? "brain" : "checklist")
                        .font(Typography.heading)
                    if editing {
                        TextField("Text", text: $text, axis: .vertical)
                            .textFieldStyle(.roundedBorder)
                    } else {
                        if let original = proposal.originalText, proposal.action == "update" {
                            Text(original).strikethrough().foregroundStyle(Palette.secondaryText)
                        }
                        Text(proposal.text)
                    }
                    detail(proposal)
                    HStack {
                        if proposal.action != "delete", proposal.action != "forget" {
                            Button(editing ? "Done Editing" : "Edit") {
                                if !editing { text = proposal.text }
                                editing.toggle()
                            }
                        }
                        Spacer()
                        Button("Not Now") { onAnswer(false, nil) }
                        Button(proposal.kind == "memory" ? "Save" : "Confirm") {
                            onAnswer(true, editing && text != proposal.text ? text : nil)
                        }
                        .buttonStyle(.borderedProminent)
                        .keyboardShortcut(.defaultAction)
                    }
                }
            }
        }
    }

    private func heading(_ proposal: Proposal) -> String {
        switch (proposal.kind, proposal.action) {
        case ("memory", "forget"): String(localized: "Forget this?")
        case ("memory", _): String(localized: "Remember this?")
        case (_, "delete"): String(localized: "Delete this to-do?")
        case (_, "update"): String(localized: "Change this to-do?")
        default: String(localized: "Add this to-do?")
        }
    }

    @ViewBuilder private func detail(_ proposal: Proposal) -> some View {
        let facts = [
            proposal.dueDate.map { String(localized: "Due \($0)") }, proposal.owner,
            proposal.meetingTitle.map { String(localized: "From “\($0)”") },
            proposal.about.flatMap { $0.count == 2 ? $0[1] : nil },
        ].compactMap { $0 }
        if !facts.isEmpty {
            Text(facts.joined(separator: " · "))
                .font(Typography.caption)
                .foregroundStyle(Palette.secondaryText)
        }
    }
}
