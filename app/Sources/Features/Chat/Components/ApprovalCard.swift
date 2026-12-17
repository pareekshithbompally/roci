import Client
import SwiftUI
import UI

/// A to-do, memory or calendar event the model proposes: the user edits its words, saves it or says not now. Nothing is
/// saved without them.
struct ApprovalCard: View {
    let request: ApprovalRequest
    let progress: ApprovalProgress?
    let onAnswer: (_ approved: Bool, _ editedText: String?) -> Void
    @Environment(\.appleApps) private var apps
    @Environment(\.openDestination) private var openDestination
    @Environment(\.calendar) private var calendar
    @State private var editing = false
    @State private var text = ""

    private var proposal: Proposal { request.proposal }

    var body: some View {
        ActionCard(
            editing ? text : proposal.text, glyph: glyph, outcome: outcome, facts: facts,
            isWorking: progress == .saving,
            onOpen: saved
        ) {
            if let original = proposal.originalText, proposal.action == .update, original != proposal.text {
                Text(original).strikethrough().font(Typography.callout).foregroundStyle(Palette.secondaryText)
            }
            if editing, progress != .saved {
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
        Button("Not Now") { onAnswer(false, nil) }
        Button(words.confirm) { onAnswer(true, editing && text != proposal.text ? text : nil) }
            .buttonStyle(.borderedProminent)
            .keyboardShortcut(.defaultAction)
    }

    private var glyph: Glyph {
        switch proposal.kind {
        case .todo: .symbol("checklist")
        case .memory: .symbol("brain")
        case .event: apps.glyph(.calendar)
        }
    }

    private var outcome: ActionOutcome? {
        switch progress {
        case .saved: .done(words.done)
        case .failed: .failed(String(localized: "Couldn’t save it. Nothing was changed."))
        case .saving, nil: nil
        }
    }

    /// Opens where it was saved, once it is; a memory or something deleted has nowhere to open.
    private var saved: (() -> Void)? {
        guard progress == .saved else { return nil }
        switch (proposal.kind, proposal.action) {
        case (.event, _): return { openDestination(.calendar) }
        case (.todo, .create), (.todo, .update): return { openDestination(.todos) }
        default: return nil
        }
    }

    /// The button that saves it, and what is said once it has.
    private var words: (confirm: String, done: String) {
        switch (proposal.kind, proposal.action) {
        case (.event, .update): (String(localized: "Change Event"), String(localized: "Changed in Calendar"))
        case (.event, _): (String(localized: "Add Event"), String(localized: "Added to Calendar"))
        case (.memory, .forget): (String(localized: "Forget"), String(localized: "Forgotten"))
        case (.memory, _): (String(localized: "Remember"), String(localized: "Remembered"))
        case (.todo, .delete): (String(localized: "Delete To-do"), String(localized: "Deleted"))
        case (.todo, .update): (String(localized: "Change To-do"), String(localized: "Changed in To-dos"))
        case (.todo, _): (String(localized: "Add To-do"), String(localized: "Added to To-dos"))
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

#Preview("Approval cards", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewWindowHeight)) {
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
            ], id: \.self
        ) { proposal in
            ApprovalCard(request: ApprovalRequest(approvalId: proposal.text, proposal: proposal), progress: nil) {
                _, _ in
            }
        }
        ApprovalCard(
            request: ApprovalRequest(
                approvalId: "saved", proposal: Proposal(kind: .todo, action: .create, text: "Book the room")),
            progress: .saved
        ) { _, _ in }
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
