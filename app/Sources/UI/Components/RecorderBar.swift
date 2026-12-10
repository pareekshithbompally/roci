import SwiftUI

/// The page's recorder in the player's slot (design-system §5): dot, clock, levels, Pause or Resume, Stop, ⋯ Save for Later.
public struct RecorderBar: View {
    /// The ⋯ menu's name and tooltip.
    private static let more = String(localized: "More")
    private let recorded: Duration
    private let since: Date?
    private let levels: [Float]
    private let onPause: () -> Void
    private let onResume: () -> Void
    private let onStop: () -> Void
    private let onSaveForLater: () -> Void

    /// `recorded`: the time recorded as of `since`, when it last ran on (nil while paused).
    public init(
        recorded: Duration, since: Date?, levels: [Float], onPause: @escaping () -> Void,
        onResume: @escaping () -> Void, onStop: @escaping () -> Void, onSaveForLater: @escaping () -> Void
    ) {
        self.recorded = recorded
        self.since = since
        self.levels = levels
        self.onPause = onPause
        self.onResume = onResume
        self.onStop = onStop
        self.onSaveForLater = onSaveForLater
    }

    private var isPaused: Bool { since == nil }

    public var body: some View {
        HStack(spacing: Spacing.medium) {
            Image(systemName: isPaused ? "pause.circle.fill" : "record.circle.fill")
                .foregroundStyle(isPaused ? Palette.secondaryText : Palette.recording)
                .font(Typography.prose)
            TimelineView(.periodic(from: .now, by: 1)) { context in
                Text(ClockText.format(elapsed(at: context.date)))
                    .font(Typography.figure)
                    .foregroundStyle(Palette.primaryText)
            }
            LevelMeter(levels: isPaused ? [] : levels, tint: Palette.secondaryText)
                .frame(maxWidth: .infinity, maxHeight: IconSize.medium)
            Button(
                isPaused ? String(localized: "Resume") : String(localized: "Pause"),
                systemImage: isPaused ? "play.fill" : "pause.fill",
                action: isPaused ? onResume : onPause
            )
            .action(.secondary)
            Button(String(localized: "Stop"), systemImage: "stop.fill", action: onStop)
                .action(.destructive)
                .contextMenu { saveForLater }
            Menu {
                saveForLater
            } label: {
                Label(Self.more, systemImage: "ellipsis")
            }
            .labelStyle(.iconOnly)
            .menuIndicator(.hidden)
            .fixedSize()
            .help(Self.more)
        }
        .pageColumn()
        .padding(.vertical, Spacing.medium)
        .background(Palette.raised)
        .overlay(alignment: .top) { Divider() }
    }

    /// Stops and keeps the recording to transcribe later.
    private var saveForLater: some View {
        Button(String(localized: "Save for Later"), systemImage: "tray.and.arrow.down", action: onSaveForLater)
    }

    /// The time recorded by `date`: what was recorded, plus the time since it last ran on, unless paused.
    private func elapsed(at date: Date) -> TimeInterval {
        let base = Double(recorded.components.seconds) + Double(recorded.components.attoseconds) / 1e18
        return base + (since.map { date.timeIntervalSince($0) } ?? 0)
    }
}

#Preview("Recorder bar", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    VStack {
        Spacer()
        RecorderBar(
            recorded: .seconds(724), since: .now, levels: (0..<48).map { Float($0 % 7) / 7 }, onPause: {},
            onResume: {}, onStop: {}, onSaveForLater: {})
    }
    .background(Palette.page)
}
