import Client
import SwiftUI

/// What the chat asks the person, over the composer, one at a time: a tool call its reply is held by, then the changes
/// the latest reply proposed. Answered, it shows in the reply. Its own view, so a streaming reply redraws this alone.
struct ComposerRequest: View {
    let model: ChatViewModel
    let openSettings: (SettingsPane) -> Void

    var body: some View {
        let proposals = model.waitingProposals
        let waiting = model.mcpApprovals.count + proposals.count - 1
        if let request = model.mcpApprovals.first {
            McpApprovalCard(request: request, waiting: waiting) { decision in
                Task { await model.answer(request, decision: decision) }
            }
            .id(request.callId)
        } else if let asked = proposals.first {
            ProposalCard(
                proposal: asked.proposal, answer: model.proposalAnswers[asked.id], place: .composer(waiting: waiting),
                openSettings: openSettings,
                onAnswer: { approved, edits in
                    Task { await model.answer(asked.callId, of: asked.turn, approved: approved, edits: edits) }
                },
                onUndo: {}
            )
            .id(asked.id)
        }
    }
}
