import Client
import SwiftUI
import UI

/// A routine a chat drafted, changed or would delete: when it runs, with what, and Try It before it is turned on.
struct RoutineProposalCard: View {
    let proposal: Proposal
    let change: RoutineChange
    let answer: ProposalAnswer?
    let place: ActionCardPlace
    /// The skill it runs, to read; nil when it can't be shown.
    let skill: SkillText?
    let tried: RoutineRun?
    /// Runs the draft once; nil where it is no longer asked.
    let onTry: (() -> Void)?
    let onAnswer: (_ approved: Bool) -> Void
    @Environment(\.openDestination) private var openDestination
    @State private var isReading = false

    private var isWaiting: Bool { proposal.decision == .proposed }

    var body: some View {
        ActionCard(
            change.routine.name, glyph: .symbol(RoutinesCopy.symbol),
            outcome: proposal.outcome(answer, done: words.done, declined: words.declined), facts: Text(kind),
            isWorking: answer == .saving, place: place, onOpen: saved
        ) {
            if proposal.action != .delete { rows }
            if let tried { RunRow(run: tried) }
            if proposal.decision == .committed { LoginOfferNotice() }
        } choices: {
            Button(SharedCopy.notNow) { onAnswer(false) }
            Button(words.confirm) { onAnswer(true) }.buttonStyle(.borderedProminent)
        }
        .sheet(isPresented: $isReading) {
            if let skill { SkillReader(text: skill) { isReading = false } }
        }
    }

    @ViewBuilder private var rows: some View {
        fact(RoutinesCopy.whenLabel) { RoutinesCopy.when($0.trigger) }
        if let name = change.skillName {
            SkillFact(name: name, onOpen: skill == nil ? nil : { isReading = true })
        } else if before?.skillId != nil {
            CardFact(RoutinesCopy.skill, RoutinesCopy.noSkill)
        }
        if change.routine.request != nil || change.original?.request != nil {
            fact(change.skillName == nil ? RoutinesCopy.whatItDoes : RoutinesCopy.alsoTold) {
                $0.request ?? String(localized: "nothing")
            }
        }
        fact(RoutinesCopy.uses) { RoutinesCopy.uses($0.tools) }
        if change.routine.model != before?.model {
            CardFact(RoutinesCopy.model, change.modelName ?? RoutinesCopy.chatModel)
        }
        if change.routine.enabled != (before?.enabled ?? true) {
            fact(RoutinesCopy.status) { RoutinesCopy.section($0.enabled ? .on : .off) }
        }
        if change.routine.notify != (before?.notify ?? .result) {
            fact(RoutinesCopy.notifyMe) { RoutinesCopy.notify($0.notify) }
        }
        if isWaiting, proposal.action == .create, tried == nil, let onTry {
            HStack {
                CardFact(String(localized: "Test"), String(localized: "Run it once before turning it on"))
                Button(String(localized: "Try It"), action: onTry).buttonStyle(.textLink)
            }
        }
    }

    /// What it was; a new one was nothing, even once Try It saved it.
    private var before: RoutineDraft? { proposal.action == .create ? nil : change.original }

    /// One of its facts, with what it was when an update changes it.
    private func fact(_ label: String, _ value: (RoutineDraft) -> String) -> CardFact<Text> {
        let now = value(change.routine)
        guard proposal.action == .update, let before = change.original.map(value), before != now else {
            return CardFact(label, now)
        }
        return CardFact(label, String(localized: "\(now) (was \(before))"))
    }

    private var kind: String {
        switch proposal.action {
        case .create: String(localized: "New routine")
        case .update: String(localized: "Routine change")
        case .delete: String(localized: "Routine")
        }
    }

    private var words: (confirm: String, done: String, declined: String) {
        switch proposal.action {
        case .create:
            (String(localized: "Add Routine"), String(localized: "Added to Routines"), String(localized: "Not added"))
        case .update:
            (String(localized: "Change Routine"), String(localized: "Changed"), String(localized: "Not changed"))
        case .delete:
            (String(localized: "Delete Routine"), String(localized: "Deleted"), String(localized: "Not deleted"))
        }
    }

    /// Opens the routine once it is saved.
    private var saved: (() -> Void)? {
        guard proposal.decision == .committed, proposal.action != .delete else { return nil }
        return { openDestination(change.routine.id.map { .routine(id: $0) } ?? .routines) }
    }
}
