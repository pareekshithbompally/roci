import SwiftUI

/// A meeting's audio in its page dock: the recorder's pill that morphs into the player, compact while notes are written.
public struct MeetingDock: View {
    /// What the dock shows: the recorder's pill, the player, or a quiet line once the audio was removed.
    public enum State: Equatable {
        /// `levels`: the live mic mark's bars (0…1), empty while it's silent.
        case recording(clock: Clock, isPaused: Bool, isLive: Bool, hasWords: Bool, levels: [Float])
        case playing(AudioPlayback)
        case audioRemoved

        public static func == (lhs: State, rhs: State) -> Bool {
            switch (lhs, rhs) {
            case (.recording(let a, let b, let c, let d, let e), .recording(let f, let g, let h, let i, let j)):
                (a, b, c, d, e) == (f, g, h, i, j)
            case (.playing(let lhs), .playing(let rhs)): lhs === rhs
            case (.audioRemoved, .audioRemoved): true
            default: false
            }
        }

        /// Which shape shows: the one value the morph follows.
        fileprivate var kind: Kind {
            switch self {
            case .recording: .pill
            case .playing: .player
            case .audioRemoved: .line
            }
        }
    }

    /// The recording's time: recorded as of `since`, when it last ran on (nil while paused).
    public struct Clock: Equatable {
        public let recorded: Duration
        public let since: Date?

        public init(recorded: Duration, since: Date?) {
            self.recorded = recorded
            self.since = since
        }

        /// The time recorded by `date`: what was recorded, plus the time since it last ran on.
        fileprivate func elapsed(at date: Date) -> TimeInterval {
            let base = Double(recorded.components.seconds) + Double(recorded.components.attoseconds) / 1e18
            return base + (since.map { date.timeIntervalSince($0) } ?? 0)
        }
    }

    /// The dock's shapes, morphing one into the other.
    fileprivate enum Kind {
        case pill, player, line
    }

    /// How many bars the live mic mark draws.
    public static let micBars = 3
    /// The mic mark's bars held still under Reduce Motion.
    private static let stillLevel: Float = 0.5
    /// The mic mark's bars while it waits (before the first words, in silence, paused): low and flat.
    private static let quietLevel: Float = 0.15
    private static let more = String(localized: "More")
    private static let audioRemoved = String(localized: "The recording’s audio was removed.")

    private let state: State
    private let model: ModelBadge?
    private let onPause: () -> Void
    private let onResume: () -> Void
    private let onStop: () -> Void
    private let onSaveForLater: () -> Void
    /// Shown small, so the Format tools have the dock's room.
    private var isCompact = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.motionHeld) private var motionHeld

    /// `model`: the speech model transcribing the recording, named in its pill.
    public init(
        _ state: State, model: ModelBadge? = nil, onPause: @escaping () -> Void, onResume: @escaping () -> Void,
        onStop: @escaping () -> Void, onSaveForLater: @escaping () -> Void
    ) {
        self.state = state
        self.model = model
        self.onPause = onPause
        self.onResume = onResume
        self.onStop = onStop
        self.onSaveForLater = onSaveForLater
    }

    public var body: some View {
        Group {
            switch state {
            case .recording(let clock, let isPaused, let isLive, let hasWords, let levels):
                // The mic mark is always there; it comes alive once words land (live) and the voice is heard.
                let micActive = !isPaused && !levels.isEmpty && (hasWords || !isLive)
                if isCompact {
                    HStack(spacing: Spacing.snug) {
                        statusDot(isPaused: isPaused)
                        clockText(clock)
                    }
                } else {
                    pill(clock: clock, isPaused: isPaused, micLevels: micActive ? levels : nil)
                }
            case .playing(let playback):
                if isCompact {
                    HStack(spacing: Spacing.small) {
                        PlayerButton.playPause(playback)
                        Text(ClockText.format(playback.position)).modifier(TimeLabel())
                    }
                } else {
                    // A set width: a scrubber taking whatever the dock offers loops its layout (measured).
                    AudioPlayerControls(playback).frame(width: Layout.dockPlayerWidth)
                }
            case .audioRemoved:
                if !isCompact {
                    Text(Self.audioRemoved)
                        .font(Typography.callout)
                        .foregroundStyle(Palette.secondaryText)
                }
            }
        }
        // Stop: the pill becomes the player in the dock's one capsule (docs/UI.md §7).
        .motion(Motion.standard, value: state.kind)
    }

    /// A plain status dot, never a button: red while recording, grey while paused (Stop is the red button).
    private func statusDot(isPaused: Bool) -> some View {
        Image(systemName: "circle.fill")
            .foregroundStyle(isPaused ? Palette.secondaryText : Palette.recording)
            .font(Typography.caption)
            .accessibilityLabel(isPaused ? String(localized: "Paused") : String(localized: "Recording"))
    }

    private func clockText(_ clock: Clock) -> some View {
        TimelineView(.periodic(from: .now, by: Motion.clockTick)) { context in
            Text(ClockText.format(clock.elapsed(at: context.date)))
                .font(Typography.figure)
                .foregroundStyle(Palette.primaryText)
        }
    }

    /// The live mic mark: `levels` while active (held still under Reduce Motion), else flat quiet bars.
    private func micMark(_ levels: [Float]?) -> some View {
        let quiet = Array(repeating: Self.quietLevel, count: Self.micBars)
        let still = Array(repeating: Self.stillLevel, count: Self.micBars)
        let shown = levels.map { reduceMotion || motionHeld ? still : $0 } ?? quiet
        return LevelMeter(levels: shown, tint: levels == nil ? Palette.tertiaryText : Palette.recording)
            .frame(width: IconSize.small, height: IconSize.xSmall)
            .padding(.trailing, Spacing.xSmall)
            .accessibilityHidden(true)
    }

    /// The recorder: its dot (the pause mark while paused), the clock, the mic mark, Pause or Resume, Stop and ⋯.
    private func pill(clock: Clock, isPaused: Bool, micLevels: [Float]?) -> some View {
        HStack(spacing: Spacing.snug) {
            statusDot(isPaused: isPaused)
            clockText(clock)
            // Always in the pill at one size, so nothing shifts; quiet and grey until active, then red with the voice.
            micMark(micLevels)
            if let model { model }
            Button(
                isPaused ? String(localized: "Resume") : String(localized: "Pause"),
                systemImage: isPaused ? "play.fill" : "pause.fill",
                action: isPaused ? onResume : onPause
            )
            .action(.secondary)
            .help(isPaused ? String(localized: "Resume") : String(localized: "Pause"))
            Button(String(localized: "Stop"), systemImage: "stop.fill", action: onStop)
                .action(.destructive)
                .help(String(localized: "Stop"))
                .contextMenu { saveForLater }
            Menu {
                saveForLater
            } label: {
                Label(Self.more, systemImage: "ellipsis")
            }
            .menuIndicator(.hidden)
            .fixedSize()
            .help(Self.more)
        }
        .labelStyle(.iconOnly)
        .buttonBorderShape(.circle)
        .fixedSize()
    }

    /// Whether it shows anything at `isCompact`: removed audio has nothing to show small.
    func isEmpty(compact: Bool) -> Bool {
        compact && state == .audioRemoved
    }

    /// The dock's audio shown small (`isCompact`) or whole.
    func compact(_ isCompact: Bool) -> MeetingDock {
        var dock = self
        dock.isCompact = isCompact
        return dock
    }

    /// Stops and keeps the recording to transcribe later.
    private var saveForLater: some View {
        Button(String(localized: "Save for Later"), systemImage: "tray.and.arrow.down", action: onSaveForLater)
            .labelStyle(.titleAndIcon)
    }
}

#Preview("Meeting dock", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    VStack {
        Spacer()
        MeetingDock(
            .recording(
                clock: .init(recorded: .seconds(724), since: .now), isPaused: false, isLive: true, hasWords: true,
                levels: [0.3, 0.9, 0.5]),
            onPause: {}, onResume: {}, onStop: {}, onSaveForLater: {})
        MeetingDock(.playing(AudioPlayback()), onPause: {}, onResume: {}, onStop: {}, onSaveForLater: {})
    }
    .background(Palette.page)
}
