#if os(iOS)
    import Client
    import Foundation
    import UI

    /// Every word dictating on the iPhone shows.
    enum PhoneSpeechCopy {
        static let title = String(localized: "Dictation")
        static let dictate = String(localized: "Dictate")
        static let done = String(localized: "Done")
        static let goBack = String(localized: "Swipe right along the bottom edge to go back. Your words go in there.")

        // Settings
        static let inRoci = String(localized: "In Roci")
        static let usesMac = String(localized: "Uses your Mac")
        static let onThisPhone = String(localized: "On This iPhone")
        static let onThisPhoneNote = String(localized: "For the keyboard, and when your Mac is away.")
        static let words = String(localized: "Words")
        static let vocabulary = String(localized: "Custom Vocabulary")
        static let vocabularyNote = String(localized: "Shared with your Mac.")
        static let noTerms = String(localized: "Add names and words to spell your way.")
        static let resume = String(localized: "Resume")
        static let chosen = String(localized: "Chosen")
        /// What a model knows, and its size until it is here: "English · 731 MB".
        /// One that must be told its languages, once here: those told.
        static func facts(_ speech: PhoneSpeechModel) -> String {
            if speech.state == .ready, speech.needsLanguages {
                let told = speech.languages.filter(\.isSpoken).map(\.code)
                if told.isEmpty { return chooseLanguages }
                if !speech.isBuiltIn { return VoiceWords.languages(told) ?? chooseLanguages }
            }
            if let language = speech.builtInLanguage { return joinFacts(VoiceWords.languages([language]), builtIn) }
            let knows = knownLanguages(speech.languages.map(\.code))
            let size = speech.state == .ready ? nil : speech.bytes.formatted(.byteCount(style: .file))
            return joinFacts(knows, size)
        }
        private static func joinFacts(_ facts: String?...) -> String {
            facts.compactMap(\.self).joined(separator: MenuOption.factSeparator)
        }
        static let builtIn = String(localized: "Built in")
        /// Which models the keyboard can run by itself.
        static func modelNote(_ builtIn: String, appName: String) -> String {
            String(localized: "The keyboard runs \(builtIn) by itself. The others need \(appName) open for a moment.")
        }
        static func oneLanguage(_ language: String) -> String {
            String(localized: "It writes one language at a time, now \(PersonalizationWords.language(language)).")
        }
        /// Its language, "Indian languages" when most of them are at home there, else how many.
        private static func knownLanguages(_ codes: [String]) -> String? {
            let indian = codes.filter { code in
                let whole = Locale.Language(identifier: Locale.Language(identifier: code).maximalIdentifier)
                return whole.region == .india
            }
            if codes.count > 1, indian.count * 2 > codes.count { return String(localized: "Indian languages") }
            return VoiceWords.languages(codes)
        }
        /// How far a download is: "292 of 731 MB"; Preparing… until that is known.
        static func downloaded(_ fraction: Double?, of bytes: Int) -> String {
            guard let fraction else { return ModelWords.progress(nil) }
            let count = ByteCountFormatter()
            count.countStyle = .file
            count.allowedUnits = bytes < 1_000_000_000 ? .useMB : .useGB
            let whole = count.string(fromByteCount: Int64(bytes))
            count.includesUnit = false
            let done = count.string(fromByteCount: Int64(Double(bytes) * fraction))
            return String(localized: "\(done) of \(whole)")
        }
        static func cancelDownload(_ name: String) -> String { String(localized: "Cancel downloading \(name)") }
        static let languages = String(localized: "Languages You Speak")
        static let chooseLanguages = String(localized: "Choose your languages")
        static let useModel = String(localized: "Use This Model")
        static let keyboard = String(localized: "Keyboard")
        static let keepMicOn = String(localized: "Keep Microphone On")
        static func keepMicOnNote(appName: String) -> String {
            String(localized: "While it is on, the keyboard starts without opening \(appName).")
        }
        static func minutes(_ minutes: Int) -> String {
            minutes == 0
                ? String(localized: "Off") : Duration.seconds(minutes * 60).formatted(.units(allowed: [.minutes]))
        }
        static func deleteModel(_ name: String) -> String { String(localized: "Delete \(name)?") }
        static let deleteModelNote = String(localized: "You can download it again.")

        // Setup
        static let setUp = String(localized: "Set Up Dictation")
        static let notSetUp = String(localized: "Not set up yet")
        static let chooseModel = String(localized: "Choose a Speech Model")
        static let turnOn = String(localized: "Turn On")
        static let ready = String(localized: "Ready")
        static let microphone = String(localized: "Microphone")
        static func keyboardNote(appName: String) -> String {
            String(localized: "Turn on \(appName) and Full Access")
        }
        static let tryKeyboard = String(localized: "Try the Keyboard")
        static func tryIt(appName: String) -> String { String(localized: "Tap here, then switch to \(appName)") }

        // Activity
        static let activity = String(localized: "Activity")
        static let waiting = String(localized: "Waiting for Your Mac")
        static func waitingCount(_ count: Int) -> String {
            count == 1 ? String(localized: "1 dictation waiting") : String(localized: "\(count) dictations waiting")
        }
        static let macRemoved = String(localized: "Mac Removed")
        static let macRemovedNote = String(
            localized: "Not sent to your other Macs. Pair with that Mac again to send them.")
        static let deleteOrphanedNote = String(localized: "It’s only on this iPhone. This can’t be undone.")
        static let waitingNote = String(localized: "Sent when your Mac is connected")
        static let deleteWaitingNote = String(localized: "Your Mac hasn’t got it yet. This can’t be undone.")
        static let micOn = String(localized: "Microphone On")
        static func micUntil(_ end: Date) -> String {
            String(localized: "Until \(end.formatted(date: .omitted, time: .shortened))")
        }
        static let turnOff = String(localized: "Turn Off")
    }
#endif
