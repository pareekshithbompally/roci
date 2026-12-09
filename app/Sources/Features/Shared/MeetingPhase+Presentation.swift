import Client
import Foundation

/// How the app shows a meeting's phase (Rust decides the phase; this only words and draws it).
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

    public var systemImage: String {
        switch self {
        case .recording: "record.circle.fill"
        case .captured: "waveform.badge.exclamationmark"
        case .transcribing: "text.bubble"
        case .transcribed: "doc.text"
        case .summarizing: "sparkles"
        case .ready: "checkmark.circle"
        case .failed: "exclamationmark.triangle"
        }
    }

    public var isFailure: Bool {
        if case .failed = self { true } else { false }
    }
}
