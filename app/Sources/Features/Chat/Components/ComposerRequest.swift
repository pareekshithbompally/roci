import Client
import SwiftUI

/// What the chat asks the person, over the composer, one at a time: a tool call its reply is held by.
struct ComposerRequest: View {
    let model: ChatViewModel
    let openSettings: (SettingsPane) -> Void
    @Environment(\.loginOffer) private var loginOffer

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
                skill: asked.proposal.routine?.routine.skillId.flatMap { model.skillText(id: $0) },
                tried: model.triedRuns[asked.id],
                onTry: { Task { await model.tryRoutine(asked) } },
                onAnswer: { approved, edits in
                    Task {
                        await model.answer(asked.callId, of: asked.turn, approved: approved, edits: edits)
                        if turnsRoutineOn(asked) { loginOffer?.offer() }
                    }
                },
                onUndo: {}
            )
            .id(asked.id)
        }
    }

    /// Its answer saved a routine that is on.
    private func turnsRoutineOn(_ asked: ChatViewModel.WaitingProposal) -> Bool {
        guard case .settled(let settled) = model.proposalAnswers[asked.id], settled.decision == .committed else {
            return false
        }
        return settled.action != .delete && settled.routine?.routine.enabled == true
    }
}
