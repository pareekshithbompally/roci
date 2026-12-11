import Client
import SwiftUI
import UI

/// How the app shows a meeting's phase: one mark for the sidebar and the page; Rust decides the phase.
extension MeetingPhase {
    public var label: String {
        switch self {
        case .recording: String(localized: "Recording")
        case .captured: String(localized: "Not transcribed")
        case .transcribing: String(localized: "Transcribing")
        case .transcribed: String(localized: "Not summarized")
        case .summarizing: String(localized: "Summarizing")
        case .ready: String(localized: "Ready")
        case .failed(let step, _, _):
            switch step {
            case .record: String(localized: "Couldn't record")
            case .transcribe: String(localized: "Couldn't transcribe")
            case .summarize: String(localized: "Couldn't summarize")
            }
        }
    }

    /// The phase's symbol; a ready meeting shows its kind's own.
    public var systemImage: String {
        switch self {
        case .recording: "record.circle.fill"
        case .captured: SessionSymbol.meeting
        case .transcribing: "text.bubble"
        case .transcribed: "doc.text"
        case .summarizing: "sparkles"
        case .ready: SessionSymbol.meeting
        case .failed: "exclamationmark.triangle"
        }
    }

    /// The mark's colour, as `StatusBadge`'s tones: red only for recording and failure, the accent while work runs.
    public var tint: Color {
        switch self {
        case .recording: Palette.recording
        case .transcribing, .summarizing: Palette.accent
        case .failed: Palette.failure
        case .captured, .transcribed, .ready: Palette.secondaryText
        }
    }

    /// What the mark does: it moves only while work runs.
    public var activity: SymbolActivity {
        switch self {
        case .recording: .pulse
        case .transcribing, .summarizing: .variableColor
        case .captured, .transcribed, .ready, .failed: .none
        }
    }

    /// The page notice's tone for this phase: a waiting step is a normal state, not a warning.
    public var noticeTone: StatusBadge.Tone {
        switch self {
        case .failed: .failure
        case .transcribing, .summarizing: .active
        case .recording, .captured, .transcribed, .ready: .neutral
        }
    }

    public var isFailure: Bool {
        if case .failed = self { true } else { false }
    }
}
