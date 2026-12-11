import Client
import SwiftUI
import UI

/// A meeting or chat in Recents: a chat's symbol, or a meeting's phase mark (`MeetingPhase+Presentation`, §7).
struct HistoryRow: View {
    let item: SessionItem
    let isSelected: Bool

    var body: some View {
        Row(
            item.title.isEmpty ? String(localized: "Untitled") : item.title,
            systemImage: phase?.systemImage ?? SessionSymbol.of(item), tint: phase?.tint ?? Palette.secondaryText,
            isSelected: isSelected
        )
        .symbolActivity(phase?.activity ?? .none)
        .help(helpText)
    }

    private var phase: MeetingPhase? {
        if case .meeting(let meeting) = item { meeting.phase } else { nil }
    }

    private var helpText: String {
        [item.title, phase.map(\.label)].compactMap { $0 }.joined(separator: " · ")
    }
}
