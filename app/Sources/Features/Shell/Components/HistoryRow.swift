import Client
import SwiftUI
import UI

/// A meeting or chat in Recents. A chat is its title; a meeting has the waveform, or its phase when it is working or
/// failed (docs/design-system.md §7).
struct HistoryRow: View {
    let item: SessionItem
    let isSelected: Bool

    var body: some View {
        Row(
            item.title.isEmpty ? String(localized: "Untitled") : item.title, systemImage: icon, tint: tint,
            isSelected: isSelected
        )
        .help(helpText)
    }

    private var phase: MeetingPhase? {
        if case .meeting(let meeting) = item { MeetingPhase(meeting.status) } else { nil }
    }

    private var icon: String? {
        guard case .meeting = item else { return nil }
        switch phase {
        case .failed: return "exclamationmark.circle"
        case .recording, .transcribing, .summarizing: return phase?.systemImage
        default: return "waveform"
        }
    }

    private var tint: Color {
        phase?.isFailure == true ? Palette.failure : Palette.secondaryText
    }

    private var helpText: String {
        [item.title, phase.map(\.label)].compactMap { $0 }.joined(separator: " · ")
    }
}
