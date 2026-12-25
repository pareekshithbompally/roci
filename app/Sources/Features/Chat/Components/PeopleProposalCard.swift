import Client
import SwiftUI
import UI

/// Several changes to People a tool proposed: each with its reason and a tick, then what became of it.
struct PeopleProposalCard: View {
    let proposal: Proposal
    let answer: ProposalAnswer?
    let place: ActionCardPlace
    let onAnswer: (_ approved: Bool, _ edits: ProposalEdits) -> Void
    @State private var edits = ProposalEdits()

    private var changes: [EntityChange] { proposal.entities }
    private var isWaiting: Bool { proposal.decision == .proposed }
    private var ticked: Int { changes.count - edits.leftOut.count }

    var body: some View {
        ActionCard(
            PeopleCopy.changePeople(changes.count), glyph: .symbol(PeopleCopy.symbol), outcome: outcome,
            isWorking: answer == .saving, place: place
        ) {
            CappedScroll(maxHeight: Layout.toolOutputMaxHeight) {
                VStack(alignment: .leading, spacing: Spacing.medium) {
                    ForEach(Array(changes.enumerated()), id: \.offset) { place, change in
                        if isWaiting || !change.leftOut { row(change, at: place) }
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        } choices: {
            if isWaiting {
                Button(SharedCopy.notNow) { onAnswer(false, ProposalEdits()) }
                Button(PeopleCopy.approve(ticked)) { onAnswer(true, edits) }
                    .buttonStyle(.borderedProminent)
                    .disabled(ticked == 0)
            }
        }
    }

    /// A change: whose card, what it does, its facts and why; once approved, why it couldn't be saved.
    private func row(_ change: EntityChange, at place: Int) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: Spacing.small) {
            if isWaiting {
                Toggle(change.profile.name, isOn: $edits.ticks(place)).labelsHidden().toggleStyle(.checkbox)
            }
            VStack(alignment: .leading, spacing: Spacing.hairline) {
                HStack(spacing: Spacing.small) {
                    Text(change.profile.name).font(Typography.section)
                    Text(EntityChangeWords(change).title)
                        .font(Typography.callout).foregroundStyle(Palette.secondaryText)
                }
                EntityChangeFacts(change: change)
                if let problem = change.problem { FailureNote(problem) }
            }
        }
    }

    private var outcome: ActionOutcome? {
        let saved = changes.count { !$0.leftOut && $0.problem == nil }
        return proposal.outcome(
            answer, done: PeopleCopy.changesSaved(saved), declined: EntityChangeWords.notChanged)
    }
}

#Preview("People cards", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewWindowHeight)) {
    let meeting = MeetingRef(id: "standup", title: "Weekly standup", createdAt: .now)
    let noor = EntityChange(
        action: .create, entityType: "person", profile: EntityProfile(name: "Noor Khan", role: "Designer"),
        reason: "Spoke in three meetings.")
    let sam = EntityChange(
        action: .update, id: "sam", entityType: "person", profile: EntityProfile(name: "Sam Rivera"),
        heard: .init(name: "Samuel", meeting: meeting), reason: "Same role, same project.")
    let old = EntityChange(
        action: .delete, id: "old", entityType: "organization", profile: EntityProfile(name: "Old Vendor"),
        memoryCount: 2)
    let unsaved = EntityChange(
        action: .create, entityType: "person", profile: EntityProfile(name: "Asha Rao"),
        problem: "Already in People by that name.")
    VStack(spacing: Spacing.medium) {
        ForEach(
            [
                Proposal(kind: .entity, action: .update, text: "", entities: [noor, sam, old]),
                Proposal(kind: .entity, action: .update, decision: .committed, text: "", entities: [noor, unsaved]),
                Proposal(kind: .entity, action: .update, decision: .declined, text: "", entities: [noor, sam]),
            ], id: \.self
        ) { ProposalCard(proposal: $0, answer: nil) { _, _ in } }
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
