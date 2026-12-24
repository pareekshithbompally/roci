import Client
import SwiftUI
import UI

/// One run: what it found, heavier until it is opened. It opens its result; one whose chat was deleted keeps its line.
struct RunRow: View {
    let run: RoutineRun
    /// Whose run it is, where runs of several routines show together.
    var namesRoutine = false

    var body: some View {
        if let chat = run.chatId {
            DestinationLink(
                title, context: context, systemImage: mark.symbol, tint: mark.tint, fact: fact, when: when,
                isNew: isNew,
                to: .result(chatId: chat))
        } else {
            ItemRow(
                title, systemImage: mark.symbol, tint: mark.tint, context: context, fact: fact, when: when,
                isNew: isNew,
                hovers: false)
        }
    }

    private var title: String { RoutinesCopy.headline(run) }
    private var isNew: Bool { !run.seen && !run.status.isLive }

    private var mark: (symbol: String, tint: Color) {
        switch run.status {
        case .queued, .running: ("circle.dotted", Palette.accent)
        case .failed: ("exclamationmark.triangle", Palette.failure)
        case .done, .stopped:
            isNew ? ("circlebadge.fill", Palette.accent) : ("circlebadge", Palette.tertiaryText)
        }
    }

    private var context: String? {
        guard namesRoutine else { return RoutinesCopy.facts(run) }
        return [run.routineName, run.meetingTitle].compactMap { $0 }.joined(separator: MenuOption.factSeparator)
    }

    private var when: String { RoutinesCopy.when(run.createdAt) }

    /// What waits in it for an answer.
    private var fact: RowFact? {
        guard run.waiting > 0 else { return nil }
        return .state(RoutinesCopy.toApprove(run.waiting), tone: .active, systemImage: "hand.raised")
    }
}
