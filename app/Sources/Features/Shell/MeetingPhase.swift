import Client

/// Where a meeting is in its pipeline, from its stored status, with the label and symbol the app shows for it.
public enum MeetingPhase: Hashable, Sendable {
    case recording
    case paused
    case notTranscribed
    case transcribing
    case notSummarized
    case summarizing
    case failed(step: String?)
    case ready

    /// The phase a stored status shows (`paused` comes from the recorder, not the status); nil for a status this
    /// app doesn't know.
    public init?(_ status: MeetingStatus) {
        switch status.status {
        case "recording": self = .recording
        case "captured": self = .notTranscribed
        case "transcribing": self = .transcribing
        case "transcribed": self = .notSummarized
        case "summarizing": self = .summarizing
        case "failed": self = .failed(step: status.failedStep)
        case "ready": self = .ready
        default: return nil
        }
    }

    public var label: String {
        switch self {
        case .recording: String(localized: "Recording")
        case .paused: String(localized: "Paused")
        case .notTranscribed: String(localized: "Not transcribed")
        case .transcribing: String(localized: "Transcribing")
        case .notSummarized: String(localized: "Not summarized")
        case .summarizing: String(localized: "Summarizing")
        case .failed(let step):
            switch step {
            case "record": String(localized: "Couldn't record")
            case "transcribe": String(localized: "Couldn't transcribe")
            default: String(localized: "Couldn't summarize")
            }
        case .ready: String(localized: "Ready")
        }
    }

    public var systemImage: String {
        switch self {
        case .recording: "record.circle.fill"
        case .paused: "pause.circle"
        case .notTranscribed: "waveform.badge.exclamationmark"
        case .transcribing: "text.bubble"
        case .notSummarized: "doc.text"
        case .summarizing: "sparkles"
        case .failed: "exclamationmark.triangle"
        case .ready: "checkmark.circle"
        }
    }

    public var isFailure: Bool {
        if case .failed = self { true } else { false }
    }
}
