import Client
import Foundation
import UI

/// Every word dictation shows: the mic button, the row and what is over it, its VoiceOver labels, the switch question.
enum VoiceCopy {
    static let voice = String(localized: "Voice input")
    static let startFailed = String(localized: "Couldn’t start listening")
    static let switchMic = String(localized: "Switch")
    static let openSettings = String(localized: "Open Settings")
    static let macBusy = String(localized: "Your Mac is busy")
    #if os(macOS)
        static let openSystemSettings = String(localized: "Open System Settings")
        static let permissionTitle = String(localized: "Allow Access in System Settings")
    #else
        static let openSystemSettings = openSettings
        static let permissionTitle = String(localized: "Allow the Microphone")
    #endif
    /// The HUD's note when words dictated into another app couldn't be pasted.
    static let kept = String(localized: "Copied · in Dictations")

    // MARK: A voice conversation

    static let converse = String(localized: "Talk with Roci")
    static let mute = String(localized: "Mute your microphone")
    static let unmute = String(localized: "Turn your microphone on")
    static let showChat = String(localized: "Show the chat")
    static let showStage = String(localized: "Show the voice view")
    static let end = String(localized: "End the voice conversation")
    static let voiceChanged = String(localized: "Your voice model didn’t answer. A Mac voice speaks now.")

    /// What a conversation is doing.
    static func label(_ state: ConversationState, isMuted: Bool) -> String {
        switch state {
        case .starting: String(localized: "Getting ready. You can talk.")
        case .listening: isMuted ? String(localized: "Muted") : String(localized: "Listening")
        case .thinking: String(localized: "Thinking")
        case .speaking: String(localized: "Speaking")
        case .needsApproval: String(localized: "Needs your OK")
        case .ended: String(localized: "Ending")
        }
    }

    /// The quiet line over a conversation's turns in the chat.
    static func conversationLabel(questions: Int, seconds: TimeInterval) -> String {
        let length = Duration.seconds(max(seconds, 60)).formatted(.units(allowed: [.hours, .minutes], width: .narrow))
        return [
            String(localized: "Voice conversation"),
            questions == 1 ? String(localized: "1 question") : String(localized: "\(questions) questions"), length,
        ].joined(separator: MenuOption.factSeparator)
    }

    /// The row's buttons.
    static let words = VoicePill.Words(
        cancel: String(localized: "Cancel voice input"), stop: String(localized: "Stop and put the words in the box"),
        send: String(localized: "Send"))

    /// The words stopped coming live.
    static let liveLost = String(localized: "Live text stopped — the recording will be transcribed")
    /// The Mac doesn't write it, or no longer.
    static func takenOver(isMidway: Bool) -> String {
        isMidway ? String(localized: "Mac lost. This iPhone will finish.") : String(localized: "On this iPhone")
    }

    /// What is said over the row; a failure says its reason. `live`: what has happened to the live words.
    static func notice(
        _ phase: VoicePill.Phase, live: String?, failure: DictationFailure?
    ) -> SpokenWords.Notice? {
        switch phase {
        case .empty: .empty(String(localized: "Didn’t catch anything"))
        case .failed: .failed(failed(failure))
        case .recording, .transcribing:
            live.map(SpokenWords.Notice.liveLost)
        case .starting, .done: nil
        }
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
        case .microphone:
            #if os(macOS)
                String(localized: "Turn on Microphone access for this app in Privacy & Security.")
            #else
                String(localized: "Turn on Microphone for this app in Settings.")
            #endif
        case .systemAudio:
            String(localized: "Turn on System Audio Recording access for this app in Privacy & Security.")
        }
    }

    /// What the row is doing, for VoiceOver: by phase while capturing, then by how it ended.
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
        case .meeting: String(localized: "Stop the recording and switch?")
        case .dictation: String(localized: "Stop dictating and switch?")
        case .conversation: String(localized: "End the voice conversation and switch?")
        }
    }
}
