import Client
import SwiftUI
import UI

/// A call a routine's run held for the user: every value it would send, made only once approved.
struct HeldCallCard: View {
    let proposal: Proposal
    let call: HeldCall
    let answer: ProposalAnswer?
    let place: ActionCardPlace
    let onAnswer: (_ approved: Bool) -> Void

    var body: some View {
        ActionCard(
            title, glyph: .symbol(ToolCallTitle.mcpSymbol),
            outcome: proposal.outcome(
                answer, done: String(localized: "Sent"), declined: String(localized: "Not sent")),
            facts: proposal.decision == .proposed ? Text("Not sent yet") : nil, isWorking: answer == .saving,
            place: place, onOpen: nil
        ) {
            CappedScroll(maxHeight: Layout.toolOutputMaxHeight) {
                VStack(alignment: .leading, spacing: Spacing.small) {
                    ForEach(Array(call.arguments.enumerated()), id: \.offset) { _, argument in
                        CardFact(ToolCallTitle.readable(argument.name), argument.value)
                    }
                    if let result = call.result { CardFact(String(localized: "Answer"), result) }
                }
            }
        } choices: {
            Button(SharedCopy.notNow) { onAnswer(false) }
            Button(String(localized: "Send")) { onAnswer(true) }.buttonStyle(.borderedProminent)
        }
    }

    /// The tool and its app: "Linear · create issue".
    private var title: String {
        [call.server, ToolCallTitle.readable(proposal.text)].compactMap { $0 }
            .joined(separator: MenuOption.factSeparator)
    }
}
