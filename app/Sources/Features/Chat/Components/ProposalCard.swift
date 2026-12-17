import Client
import SwiftUI
import UI

/// A change a tool proposed: asked over the composer, then in its reply with what was chosen. The person edits it, saves
/// it or says not now; nothing is saved without them.
struct ProposalCard: View {
    /// As it now is, its answer taken in.
    private let proposal: Proposal
    /// Its answer, when given since the reply was read.
    private let answer: ProposalAnswer?
    private let place: ActionCardPlace
    private let openSettings: (SettingsPane) -> Void
    private let onAnswer: (_ approved: Bool, _ edits: ProposalEdits) -> Void
    private let onUndo: () -> Void
    @Environment(\.appleApps) private var apps
    @Environment(\.openDestination) private var openDestination
    @Environment(\.calendar) private var calendar
    @State private var editing = false
    @State private var text = ""

    init(
        proposal: Proposal, answer: ProposalAnswer?, place: ActionCardPlace = .reply,
        openSettings: @escaping (SettingsPane) -> Void = { _ in },
        onAnswer: @escaping (_ approved: Bool, _ edits: ProposalEdits) -> Void, onUndo: @escaping () -> Void = {}
    ) {
        self.proposal = if case .settled(let settled) = answer { settled } else { proposal }
        self.answer = answer
        self.place = place
        self.openSettings = openSettings
        self.onAnswer = onAnswer
        self.onUndo = onUndo
    }

    private var isWaiting: Bool { proposal.decision == .proposed }

    var body: some View {
        if proposal.kind == .settings {
            SettingsProposalCard(
                proposal: proposal, answer: answer, place: place, openSettings: openSettings, onAnswer: onAnswer,
                onUndo: onUndo)
        } else {
            card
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
        } choices: {
            answers
        }
    }

    @ViewBuilder private var answers: some View {
        if ![.delete, .forget].contains(proposal.action) {
            Button(editing ? "Done Editing" : "Edit") {
                if !editing { text = proposal.text }
                editing.toggle()
            }
            Spacer()
        }
        Button("Not Now") { onAnswer(false, ProposalEdits()) }
        Button(words.confirm) { onAnswer(true, ProposalEdits(text: editing && text != proposal.text ? text : nil)) }
            .buttonStyle(.borderedProminent)
    }

    private var glyph: Glyph {
        switch proposal.kind {
        case .todo: .symbol("checklist")
        case .memory: .symbol("brain")
        case .event: apps.glyph(.calendar)
        case .settings: .symbol("gearshape")
        }
    }

    private var outcome: ActionOutcome? {
        switch proposal.decision {
        case .committed: .done(words.done)
        case .declined, .undone: .declined(words.declined)
        case .proposed: answer?.failure.map { .failed($0) }
        }
    }

    /// Opens where it was saved, once it is; a memory or something deleted has nowhere to open.
    private var saved: (() -> Void)? {
        guard proposal.decision == .committed else { return nil }
        switch (proposal.kind, proposal.action) {
        case (.event, _): return { openDestination(.calendar) }
        case (.todo, .create), (.todo, .update): return { openDestination(.todos) }
        default: return nil
        }
    }

    /// The button that saves it, and what is said once it has, or hasn’t.
    private var words: (confirm: String, done: String, declined: String) {
        switch (proposal.kind, proposal.action) {
        case (.event, .update):
            (
                String(localized: "Change Event"), String(localized: "Changed in Calendar"),
                String(localized: "Not changed")
            )
        case (.event, _):
            (String(localized: "Add Event"), String(localized: "Added to Calendar"), String(localized: "Not added"))
        case (.memory, .forget):
            (String(localized: "Forget"), String(localized: "Forgotten"), String(localized: "Kept"))
        case (.memory, _):
            (String(localized: "Remember"), String(localized: "Remembered"), String(localized: "Not remembered"))
        case (.todo, .delete):
            (String(localized: "Delete To-do"), String(localized: "Deleted"), String(localized: "Not deleted"))
        case (.todo, .update):
            (
                String(localized: "Change To-do"), String(localized: "Changed in To-dos"),
                String(localized: "Not changed")
            )
        case (.todo, _), (.settings, _):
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
        let facts = [
            proposal.dueDate.map { String(localized: "Due \(Self.day($0))") },
            proposal.reminderAt.map { at in
                String(localized: "Reminder \(at.formatted(date: .abbreviated, time: .shortened))")
            },
            proposal.owner,
            proposal.meetingTitle.map { String(localized: "From “\($0)”") },
            proposal.aboutName.map { String(localized: "About \($0)") },
        ].compactMap { $0 }
        return facts.isEmpty ? nil : Text(facts.joined(separator: MenuOption.factSeparator))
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
                Proposal(kind: .memory, action: .create, text: "Ana leads pricing", aboutName: "Ana"),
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
