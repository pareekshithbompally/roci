import Client
import SwiftUI
import UI

/// A meeting or chat in Recents: its title; a meeting with the waveform, or its phase when it is working or failed.
struct HistoryRow: View {
    let item: SessionItem

    var body: some View {
        SidebarLabel(item.title.isEmpty ? String(localized: "Untitled") : item.title, systemImage: icon, tint: tint)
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
