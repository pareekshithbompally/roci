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
        static let usesMac = String(localized: "Your Mac writes it")
        static let onThisPhone = String(localized: "On This iPhone")
        static let onThisPhoneNote = String(localized: "For the keyboard, and when your Mac is away.")
        static let words = String(localized: "Words")
        static let vocabulary = String(localized: "Custom Vocabulary")
        static let vocabularyNote = String(localized: "Shared with your Mac.")
        static let noTerms = String(localized: "Add names and words to spell your way.")
        static let resume = String(localized: "Resume")
        /// Here, what it will write for this user: "English, Hindi and 2 more"; until then what it knows and its size.
        static func facts(_ speech: PhoneSpeechModel) -> String {
            if let language = speech.builtInLanguage, speech.isTold {
                return joinFacts(PersonalizationWords.language(language), builtIn)
            }
            if speech.isBuiltIn || speech.state == .ready { return writes(speech) }
            return joinFacts(knows(speech), speech.bytes.formatted(.byteCount(style: .file)))
        }
        private static func writes(_ speech: PhoneSpeechModel) -> String {
            guard speech.isTold else { return chooseLanguages }
            let spoken = speech.spokenLanguages.map { PersonalizationWords.language($0.code) }
            if speech.languagesUse == .fixed || spoken.isEmpty { return knows(speech) }
            let more = spoken.dropFirst(namedLanguages).count
            let named = spoken.prefix(namedLanguages) + (more > 0 ? [String(localized: "\(more) more")] : [])
            return named.formatted(.list(type: .and))
        }
        /// Its one language, or how many.
        private static func knows(_ speech: PhoneSpeechModel) -> String {
            let codes = speech.languages.filter(\.supported).map(\.code)
            let named = VoiceWords.languages(codes) ?? ""
            return speech.languagesUse == .fixed ? String(localized: "\(named) only") : named
        }
        /// The most languages a row names before it counts the rest.
        private static let namedLanguages = 2
        private static func joinFacts(_ facts: String?...) -> String {
            facts.compactMap(\.self).joined(separator: MenuOption.factSeparator)
        }
        static let builtIn = String(localized: "Built in")
        /// Which models the keyboard can run by itself.
        static func modelNote(_ builtIn: String, appName: String) -> String {
            String(localized: "The keyboard runs \(builtIn) by itself. The others need \(appName) open for a moment.")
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
        static let language = String(localized: "Language")
        /// Under the languages chosen: what this model does with them, and that the choice isn't its alone.
        static func languagesNote(_ speech: PhoneSpeechModel) -> String {
            let use = PersonalizationWords.languages(speech.languagesUse, speech.languages)
            return speech.languagesUse == .fixed
                ? use : use + " " + String(localized: "The languages you choose are the same for every model.")
        }
        static let chooseLanguages = String(localized: "Choose your languages")
        static let useModel = String(localized: "Use This Model")
        static let inUse = String(localized: "In Use")
        /// Where the languages of iOS's own model come from.
        static let builtInNote = String(localized: "The languages Apple offers on this iPhone.")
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
