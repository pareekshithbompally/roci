import Client
import SwiftUI
import UI

/// A to-do or memory the model proposes: the user edits it, saves it or says not now. Nothing is saved without them.
struct ApprovalCard: View {
    let request: ApprovalRequest
    let progress: ApprovalProgress?
    let onAnswer: (_ approved: Bool, _ editedText: String?) -> Void
    @State private var editing = false
    @State private var text = ""

    private var proposal: Proposal { request.proposal }

    var body: some View {
        GlassCard {
            VStack(alignment: .leading, spacing: Spacing.small) {
                Label(heading, systemImage: proposal.kind == .memory ? "brain" : "checklist")
                    .font(Typography.heading)
                if editing {
                    TextField("Text", text: $text, axis: .vertical)
                        .textFieldStyle(.roundedBorder)
                } else {
                    if let original = proposal.originalText, proposal.action == .update {
                        Text(original).strikethrough().foregroundStyle(Palette.secondaryText)
                    }
                    Text(proposal.text)
                }
                detail
                if progress == .failed {
                    FailureNote(String(localized: "Couldn’t save it. Nothing was changed."))
                }
                footer
            }
        }
    }

    @ViewBuilder private var footer: some View {
        switch progress {
        case .saved:
            Label(String(localized: "Saved"), systemImage: "checkmark.circle.fill")
                .font(Typography.callout)
                .foregroundStyle(Palette.success)
        case .saving:
            HStack {
                Spacer()
                ProgressView().controlSize(.small)
            }
        case .failed, nil:
            HStack {
                if ![.delete, .forget].contains(proposal.action) {
                    Button(editing ? "Done Editing" : "Edit") {
                        if !editing { text = proposal.text }
                        editing.toggle()
                    }
                }
                Spacer()
                Button("Not Now") { onAnswer(false, nil) }
                Button(proposal.kind == .memory ? "Save" : "Confirm") {
                    onAnswer(true, editing && text != proposal.text ? text : nil)
                }
                .buttonStyle(.borderedProminent)
                .keyboardShortcut(.defaultAction)
            }
        }
    }

    private var heading: String {
        switch (proposal.kind, proposal.action) {
        case (.memory, .forget): String(localized: "Forget this?")
        case (.memory, _): String(localized: "Remember this?")
        case (_, .delete): String(localized: "Delete this to-do?")
        case (_, .update): String(localized: "Change this to-do?")
        default: String(localized: "Add this to-do?")
        }
    }

    @ViewBuilder private var detail: some View {
        let facts = [
            proposal.dueDate.map { String(localized: "Due \($0)") },
            proposal.reminderAt.map { at in
                String(localized: "Reminder \(at.formatted(date: .abbreviated, time: .shortened))")
            },
            proposal.owner,
            proposal.meetingTitle.map { String(localized: "From “\($0)”") },
            proposal.aboutName,
        ].compactMap { $0 }
        if !facts.isEmpty {
            Text(facts.joined(separator: " · "))
                .font(Typography.caption)
                .foregroundStyle(Palette.secondaryText)
        }
    }
}
