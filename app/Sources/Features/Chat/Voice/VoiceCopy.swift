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
    static let permissionTitle = String(localized: "Allow Access in System Settings")
    /// The HUD's note when words dictated into another app couldn't be pasted.
    static let kept = String(localized: "Copied · in Dictations")

    /// The pill's words; a failure says its reason.
    static func words(failure: DictationFailure?) -> VoicePill.Words {
        VoicePill.Words(
            placeholder: String(localized: "Listening…"), transcribing: String(localized: "Transcribing…"),
            failed: failed(failure), empty: String(localized: "Didn’t catch anything"),
            liveLost: String(localized: "Live text stopped — the recording will be transcribed"),
            cancel: String(localized: "Cancel voice input"),
            stop: String(localized: "Stop and put the words in the box"), send: String(localized: "Send"))
    }

    /// Why a dictation failed, in one sentence. Nil: an ending the app missed (a lagged event stream).
    static func failed(_ failure: DictationFailure?) -> String {
        switch failure {
        case .micUnavailable: String(localized: "Couldn’t open the microphone")
        case .modelUnavailable: String(localized: "Couldn’t load the speech model")
        case .transcriptionFailed, nil: String(localized: "Couldn’t transcribe")
        }
    }

    /// Why a dictation or recording can't start, and where to turn it on.
    static func permissionMessage(_ kind: PermissionKind) -> String {
        switch kind {
        case .microphone: String(localized: "Turn on Microphone access for this app in Privacy & Security.")
        case .systemAudio:
            String(localized: "Turn on System Audio Recording access for this app in Privacy & Security.")
        }
    }

    /// What the pill is doing, for VoiceOver: by phase while capturing, then by how it ended.
    static func label(_ phase: VoicePill.Phase, ending: DictationEnding?, failure: DictationFailure?) -> String {
        switch ending {
        case .box: return String(localized: "Transcribed")
        case .send: return String(localized: "Sent")
        case .empty: return String(localized: "Nothing heard")
        case .failed: return failed(failure)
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
