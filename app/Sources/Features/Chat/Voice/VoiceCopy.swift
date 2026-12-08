import Client
import UI

/// Every word dictation shows: the mic button, the pill, its VoiceOver labels and the switch question (the old app's
/// `DICTATION_COPY`).
enum VoiceCopy {
    static let voice = String(localized: "Voice input")
    static let startFailed = String(localized: "Couldn’t start dictation")
    static let switchMic = String(localized: "Switch")
    static let openSettings = String(localized: "Open Settings")
    static let openSystemSettings = String(localized: "Open System Settings")
    /// The HUD's note when words dictated into another app couldn't be pasted.
    static let kept = String(localized: "Copied · in Dictations")

    static let words = VoicePill.Words(
        placeholder: String(localized: "Listening…"), transcribing: String(localized: "Transcribing…"),
        failed: String(localized: "Couldn’t transcribe"), empty: String(localized: "Didn’t catch anything"),
        liveLost: String(localized: "Live text stopped — the recording will be transcribed"),
        cancel: String(localized: "Cancel voice input"), stop: String(localized: "Stop and put the words in the box"),
        send: String(localized: "Send"))

    /// What the pill is doing, for VoiceOver: by phase while capturing, then by how it ended.
    static func label(_ phase: VoicePill.Phase, ending: DictationEnding?) -> String {
        switch ending {
        case .box: return String(localized: "Transcribed")
        case .send: return String(localized: "Sent")
        case .empty: return String(localized: "Nothing heard")
        case .failed: return String(localized: "Transcription failed")
        case .cancelled: return String(localized: "Cancelled")
        case nil: break
        }
        switch phase {
        case .transcribing: return String(localized: "Transcribing")
        case .recording: return String(localized: "Recording")
        default: return String(localized: "Starting")
        }
    }

    /// The question when the microphone is taken: stop what holds it, and start the other.
    static func switchQuestion(_ holder: MicHolder) -> String {
        switch holder {
        case .meeting: String(localized: "Stop the recording and dictate?")
        case .dictation: String(localized: "Stop dictating and record?")
        }
    }
}
