import Client
import SwiftUI
import UI

/// A meeting or chat in the sidebar's Recents: icon, title, time; a meeting's status when it isn't ready.
struct HistoryRow: View {
    let item: SessionItem

    var body: some View {
        HStack(spacing: Spacing.small) {
            Image(systemName: icon)
                .foregroundStyle(Palette.secondaryText)
                .frame(width: 16)
            VStack(alignment: .leading, spacing: 1) {
                Text(item.title.isEmpty ? String(localized: "Untitled") : item.title)
                    .lineLimit(1)
                Text(item.at, format: .relative(presentation: .named))
                    .font(Typography.caption)
                    .foregroundStyle(Palette.tertiaryText)
            }
            Spacer(minLength: 0)
            if case .meeting(let meeting) = item, let phase = MeetingPhase(meeting.status), phase != .ready {
                Image(systemName: phase.systemImage)
                    .foregroundStyle(phase.isFailure ? Palette.failure : Palette.secondaryText)
                    .help(phase.label)
            }
        }
        .accessibilityElement(children: .combine)
    }

    private var icon: String {
        switch item {
        case .meeting: "waveform"
        case .chat: "bubble.left"
        }
    }
}
