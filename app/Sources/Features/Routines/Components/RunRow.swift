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
            DestinationLink(title, detail: detail, systemImage: mark.symbol, tint: mark.tint, to: .result(chatId: chat))
            {
                fact
            }
            .fontWeight(isNew ? Typography.strongWeight : nil)
        } else {
            Row(
                title, detail: detail.map { HighlightedText(text: $0) }, systemImage: mark.symbol, tint: mark.tint,
                hovers: false
            ) {
                fact.font(Typography.figure).foregroundStyle(Palette.secondaryText)
            }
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

    private var detail: String? {
        guard namesRoutine else { return RoutinesCopy.facts(run) }
        return [run.routineName, run.meetingTitle].compactMap { $0 }.joined(separator: MenuOption.factSeparator)
    }

    @ViewBuilder private var fact: some View {
        if run.waiting > 0 {
            Text(RoutinesCopy.toApprove(run.waiting)).foregroundStyle(Palette.accent)
        } else {
            Text(RoutinesCopy.when(run.createdAt))
        }
    }
}
