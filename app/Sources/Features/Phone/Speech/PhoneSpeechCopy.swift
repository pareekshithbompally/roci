#if os(iOS)
    import Foundation
    import UI

    /// Every word dictating on the iPhone shows.
    enum PhoneSpeechCopy {
        static let title = String(localized: "Dictation")
        static let dictate = String(localized: "Dictate")
        static let cancel = String(localized: "Cancel")
        static let done = String(localized: "Done")
        static let goBack = String(localized: "Swipe right along the bottom edge to go back. Your words go in there.")

        // Settings
        static let model = String(localized: "Speech Model")
        static let get = String(localized: "Get")
        static let resume = String(localized: "Resume")
        static let modelNote = String(
            localized: "Speech is turned into text on this iPhone. It works without your Mac.")
        static let languages = String(localized: "Languages You Speak")
        static let keyboard = String(localized: "Keyboard")
        static let keepMicOn = String(localized: "Keep Microphone On")
        static func keepMicOnNote(appName: String) -> String {
            String(
                localized:
                    "Your next dictation starts without opening \(appName). iOS shows an orange dot while it’s on.")
        }
        static func minutes(_ minutes: Int) -> String {
            minutes == 0
                ? String(localized: "Off") : Duration.seconds(minutes * 60).formatted(.units(allowed: [.minutes]))
        }
        static func size(_ bytes: Int) -> String { bytes.formatted(.byteCount(style: .file)) }
        static func deleteModel(_ name: String) -> String { String(localized: "Delete \(name)?") }
        static let deleteModelNote = String(localized: "You can download it again.")

        // Setup
        static let finishSetup = String(localized: "Finish Setup")
        static let ready = String(localized: "Ready")
        static let microphone = String(localized: "Microphone")
        static let addKeyboard = String(localized: "Add the Keyboard")
        static func addKeyboardNote(appName: String) -> String {
            String(localized: "In Settings, tap Keyboards and turn on \(appName).")
        }
        static let fullAccess = String(localized: "Allow Full Access")
        static func fullAccessNote(appName: String) -> String {
            String(
                localized:
                    "Lets the keyboard and \(appName) pass your words to each other. After you turn it on, tap below and switch to the keyboard once."
            )
        }
        static let tryIt = String(localized: "Try the keyboard here")
        static let openSettings = String(localized: "Open Settings")

        // Activity
        static let activity = String(localized: "Activity")
        static let nothing = String(localized: "Nothing Running")
        static let waiting = String(localized: "Waiting for Your Mac")
        static func waitingCount(_ count: Int) -> String {
            count == 1 ? String(localized: "1 dictation") : String(localized: "\(count) dictations")
        }
        static let waitingNote = String(localized: "Sent when your Mac is connected")
        static let deleteWaitingNote = String(localized: "Your Mac hasn’t got it yet. This can’t be undone.")
        static let micOn = String(localized: "Microphone On")
        static func micUntil(_ end: Date) -> String {
            String(localized: "Until \(end.formatted(date: .omitted, time: .shortened))")
        }
        static let turnOff = String(localized: "Turn Off")
    }
#endif
