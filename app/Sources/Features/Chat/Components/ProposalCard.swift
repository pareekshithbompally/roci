import Client
import SwiftUI
import UI

/// A change a tool proposed: asked over the composer, then in its reply with what was chosen.
struct ProposalCard: View {
    /// As it now is, its answer taken in.
    private let proposal: Proposal
    /// Its answer, when given since the reply was read.
    private let answer: ProposalAnswer?
    private let place: ActionCardPlace
    private let openSettings: (SettingsPane) -> Void
    /// The skill a drafted routine uses, when it is one already saved.
    private let skill: SkillText?
    /// Try It's run, once started.
    private let tried: RoutineRun?
    private let onTry: (() -> Void)?
    private let onAnswer: (_ approved: Bool, _ edits: ProposalEdits) -> Void
    private let onUndo: () -> Void
    @Environment(\.appleApps) private var apps
    @Environment(\.openDestination) private var openDestination
    @Environment(\.calendar) private var calendar
    @State private var editing = false
    @State private var text = ""
    /// The skill's whole text, being read.
    @State private var isReading = false

    init(
        proposal: Proposal, answer: ProposalAnswer?, place: ActionCardPlace = .reply,
        openSettings: @escaping (SettingsPane) -> Void = { _ in }, skill: SkillText? = nil, tried: RoutineRun? = nil,
        onTry: (() -> Void)? = nil,
        onAnswer: @escaping (_ approved: Bool, _ edits: ProposalEdits) -> Void, onUndo: @escaping () -> Void = {}
    ) {
        self.proposal = if case .settled(let settled) = answer { settled } else { proposal }
        self.answer = answer
        self.place = place
        self.openSettings = openSettings
        self.skill = skill
        self.tried = tried
        self.onTry = onTry
        self.onAnswer = onAnswer
        self.onUndo = onUndo
    }

    private var isWaiting: Bool { proposal.decision == .proposed }
    /// The one card it changes.
    private var entity: EntityChange? { proposal.entities.first }

    var body: some View {
        switch proposal.kind {
        case .settings:
            SettingsProposalCard(
                proposal: proposal, answer: answer, place: place, openSettings: openSettings, onAnswer: onAnswer,
                onUndo: onUndo)
        case .routine:
            if let change = proposal.routine {
                RoutineProposalCard(
                    proposal: proposal, change: change, answer: answer, place: place, skill: change.newSkill ?? skill,
                    tried: tried, onTry: onTry, onAnswer: { onAnswer($0, ProposalEdits()) })
            }
        case .call:
            if let call = proposal.call {
                HeldCallCard(
                    proposal: proposal, call: call, answer: answer, place: place,
                    onAnswer: { onAnswer($0, ProposalEdits()) })
            }
        case .entity where proposal.entities.count > 1:
            PeopleProposalCard(proposal: proposal, answer: answer, place: place, onAnswer: onAnswer)
        case .todo, .memory, .entity, .event, .skill: card
        }
    }

    private var card: some View {
        ActionCard(
            editing && isWaiting ? text : proposal.text, glyph: glyph, outcome: outcome, facts: facts,
            isWorking: answer == .saving, place: place,
            onOpen: saved
        ) {
            if let original = proposal.originalText, proposal.action == .update, original != proposal.text {
                Text(original).strikethrough().font(Typography.callout).foregroundStyle(Palette.secondaryText)
            }
            if editing, isWaiting {
                TextField("Text", text: $text, axis: .vertical).textFieldStyle(.roundedBorder)
            }
            if let change = entity { EntityChangeFacts(change: change) }
            if let skill = proposal.skill, proposal.action != .delete {
                Text(skill.description).font(Typography.callout).foregroundStyle(Palette.secondaryText)
                    .fixedSize(horizontal: false, vertical: true)
            }
        } choices: {
            answers
        }
        .sheet(isPresented: $isReading) {
            if let skill = proposal.skill { SkillReader(text: skill) { isReading = false } }
        }
    }

    @ViewBuilder private var answers: some View {
        if proposal.kind == .skill {
            Button(String(localized: "Show Instructions")) { isReading = true }
            Spacer()
        } else if proposal.action != .delete, proposal.kind != .entity {
            Button(editing ? "Done Editing" : "Edit") {
                if !editing { text = proposal.text }
                editing.toggle()
            }
            Spacer()
        }
        if proposal.kind == .entity { Spacer() }
        Button(SharedCopy.notNow) { onAnswer(false, ProposalEdits()) }
        Button(words.confirm) { onAnswer(true, ProposalEdits(text: editing && text != proposal.text ? text : nil)) }
            .buttonStyle(.borderedProminent)
    }

    private var glyph: Glyph {
        switch proposal.kind {
        case .todo: .symbol("checklist")
        case .memory: .symbol("brain")
        case .entity: .symbol(SessionSymbol.of(entityType: entity?.entityType ?? ""))
        case .event: apps.glyph(.calendar)
        case .skill: .symbol(SessionSymbol.skill)
        // Each has a card of its own.
        case .settings, .routine, .call: .symbol("gearshape")
        }
    }

    private var outcome: ActionOutcome? {
        proposal.outcome(answer, done: words.done, declined: words.declined)
    }

    /// Opens where it was saved, once it is; a memory or something deleted has nowhere to open.
    private var saved: (() -> Void)? {
        guard proposal.decision == .committed else { return nil }
        switch (proposal.kind, proposal.action) {
        case (.event, _): return { openDestination(.agenda(.calendar)) }
        case (.entity, _):
            guard let id = entity?.id, proposal.action != .delete else { return nil }
            return { openDestination(.entity(id: id)) }
        case (.todo, .create), (.todo, .update): return { openDestination(.agenda(.todos)) }
        case (.skill, .create), (.skill, .update): return { openSettings(.personalization) }
        default: return nil
        }
    }

    /// The button that saves it, and what is said once it has, or hasn’t.
    private var words: (confirm: String, done: String, declined: String) {
        if let entity {
            let words = EntityChangeWords(entity)
            return (words.confirm, words.done, words.declined)
        }
        return switch (proposal.kind, proposal.action) {
        case (.event, .update):
            (
                String(localized: "Change Event"), String(localized: "Changed in Calendar"),
                String(localized: "Not changed")
            )
        case (.event, _):
            (String(localized: "Add Event"), String(localized: "Added to Calendar"), String(localized: "Not added"))
        case (.memory, .delete):
            (String(localized: "Forget"), String(localized: "Forgotten"), String(localized: "Kept"))
        case (.memory, _):
            (String(localized: "Remember"), String(localized: "Remembered"), String(localized: "Not remembered"))
        case (.skill, .delete):
            (String(localized: "Delete Skill"), String(localized: "Deleted"), String(localized: "Not deleted"))
        case (.skill, .update):
            (String(localized: "Change Skill"), String(localized: "Changed"), String(localized: "Not changed"))
        case (.skill, _):
            (String(localized: "Add Skill"), String(localized: "Added to Skills"), String(localized: "Not added"))
        case (.todo, .delete):
            (String(localized: "Delete To-do"), String(localized: "Deleted"), String(localized: "Not deleted"))
        case (.todo, .update):
            (
                String(localized: "Change To-do"), String(localized: "Changed in To-dos"),
                String(localized: "Not changed")
            )
        case (.todo, _), (.entity, _), (.settings, _), (.routine, _), (.call, _):
            (String(localized: "Add To-do"), String(localized: "Added to To-dos"), String(localized: "Not added"))
        }
    }

    /// A `yyyy-mm-dd` day as the Mac writes dates; anything else as it is.
    private static func day(_ text: String) -> String {
        let style = Date.ISO8601FormatStyle(timeZone: .current).year().month().day()
        return (try? style.parse(text))?.formatted(date: .abbreviated, time: .omitted) ?? text
    }

    private var facts: Text? {
        if let event = proposal.event { return facts(of: event) }
        if let skill = proposal.skill { return Text(facts(of: skill)) }
        let facts =
            [
                proposal.dueDate.map { String(localized: "Due \(Self.day($0))") },
                proposal.reminderAt.map { at in
                    String(localized: "Reminder \(at.formatted(date: .abbreviated, time: .shortened))")
                },
                proposal.owner,
                proposal.meetingTitle.map { String(localized: "From “\($0)”") },
                proposal.aboutName.map { String(localized: "About \($0)") },
            ].compactMap { $0 } + proposal.cleared.map(Self.removal)
        return facts.isEmpty ? nil : Text(facts.joined(separator: MenuOption.factSeparator))
    }

    private static func removal(_ field: Proposal.TodoField) -> String {
        switch field {
        case .dueDate: String(localized: "Removes the due date")
        case .reminderAt: String(localized: "Removes the reminder")
        case .owner: String(localized: "Removes the owner")
        }
    }

    /// What the card does to a skill: which of its words change.
    private func facts(of skill: SkillText) -> String {
        guard let original = proposal.originalSkill else { return String(localized: "New skill") }
        if proposal.action == .delete { return String(localized: "Skill") }
        let changed = [
            original.name == skill.name ? nil : String(localized: "Was “\(original.name)”"),
            original.description == skill.description ? nil : String(localized: "New “when to use it”"),
            original.body == skill.body ? nil : String(localized: "New instructions"),
        ].compactMap { $0 }
        return changed.joined(separator: MenuOption.factSeparator)
    }

    /// When it is (the old time struck through when it moves), where, and in which calendar.
    private func facts(of event: EventDraft) -> Text {
        let when = CalendarCopy.when(event, calendar: calendar)
        let facts = Text(
            [when, event.location, event.calendarName].compactMap { $0 }.joined(separator: MenuOption.factSeparator))
        guard let original = event.original, original.start != event.start || original.end != event.end else {
            return facts
        }
        let old = Text(CalendarCopy.when(from: original.start, to: original.end, calendar: calendar)).strikethrough()
        return Text("\(old) \(facts)")
    }
}

extension Proposal {
    /// How it went, in its card's words: `done` once saved, `declined` once not.
    func outcome(_ answer: ProposalAnswer?, done: String, declined: String) -> ActionOutcome? {
        switch decision {
        case .committed: .done(done)
        case .declined, .undone: .declined(declined)
        case .proposed: answer?.failure.map { .failed($0) }
        }
    }
}

#Preview("Proposal cards", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewWindowHeight)) {
    let start = Date(timeIntervalSince1970: 1_797_586_200)
    let hour: TimeInterval = 3600
    let event = EventDraft(
        original: .init(eventId: "e1", start: start, end: start + hour), title: "Pricing review", start: start + hour,
        end: start + 2 * hour, calendarName: "Work")
    VStack(spacing: Spacing.medium) {
        ForEach(
            [
                Proposal(kind: .event, action: .update, text: "Pricing review", event: event),
                Proposal(kind: .todo, action: .create, text: "Email Ana", dueDate: "2026-12-18"),
                Proposal(
                    kind: .todo, action: .update, text: "Email Sam", owner: "Sam", cleared: [.dueDate, .reminderAt]),
                Proposal(kind: .memory, action: .create, text: "Ana leads pricing", aboutName: "Ana"),
                Proposal(
                    kind: .entity, action: .update, text: "Sam Rivera",
                    entities: [
                        EntityChange(
                            action: .update, id: "sam", entityType: "person",
                            profile: EntityProfile(name: "Sam Rivera", role: "Engineer"),
                            original: EntityProfile(name: "Sam Rivera"), reason: "Sam said so in the standup.")
                    ]),
                Proposal(
                    kind: .skill, action: .create, text: "Customer Digest",
                    skill: SkillText(
                        name: "Customer Digest", description: "Sums up customer calls. Use for customer updates.",
                        body: "Goal")),
                Proposal(kind: .todo, action: .create, decision: .committed, text: "Book the room"),
                Proposal(kind: .todo, action: .create, decision: .declined, text: "Buy a boat"),
            ], id: \.self
        ) { proposal in
            ProposalCard(proposal: proposal, answer: nil) { _, _ in }
        }
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
