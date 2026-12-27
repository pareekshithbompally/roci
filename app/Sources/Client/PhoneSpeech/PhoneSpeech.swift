#if os(iOS)
    import Foundation

    /// Speech to text on the iPhone itself: its models, its dictations and its microphone, with or without the Mac.
    public protocol PhoneSpeech: Sendable {
        // Models
        func listModels() async throws -> [PhoneSpeechModel]
        func chooseModel(id: String) async throws
        func setLanguageSpoken(code: String, isSpoken: Bool) async throws
        func setScript(_ script: SpeechScript) async throws
        /// Starts or continues a download; `modelDownloadProgressed` and `modelDownloadFinished` follow it.
        func startModelDownload(id: String) async throws
        /// Stops a download; what arrived is kept.
        func cancelModelDownload(id: String) throws
        func deleteModel(id: String) async throws

        // Dictating
        func startDictation() async throws -> DictationStart
        /// Finishes the words of dictation `id`, which is kept, then ends it with `dictationEnded`.
        func stopDictation(id: String)
        func cancelDictation(id: String)
        func getDictationState() -> DictationSnapshot?
        func dictationLevels() -> AsyncStream<DictationLevels>
        /// The downloads' and dictations' events.
        func events() -> AsyncStream<AppEvent>

        // The microphone kept open for the keyboard
        func getMicMinutes() async throws -> MicMinutes
        func setMicMinutes(_ minutes: Int) async throws
        /// Opens the microphone for the time chosen, or starts that time again; nothing when it is 0.
        func startMicSession() async throws
        func endMicSession()
        /// When the session closes: now, then each change; nil while it is closed.
        func micSessionEnds() -> AsyncStream<Date?>

        // Dictations their Mac hasn't got yet, every Mac's, the newest first
        func listWaitingDictations() async throws -> [WaitingDictation]
        func deleteWaitingDictation(id: String) async throws

        /// Roci goes to the background: returns once nothing of it runs on the GPU.
        func leaveFront() async
        func returnToFront()
    }

    /// A speech model the iPhone can run.
    public struct PhoneSpeechModel: Sendable, Hashable, Identifiable {
        public enum State: Sendable, Hashable {
            case missing
            /// Part of it is here; its download continues from there.
            case partial
            case downloading
            case ready
        }

        public var id: String
        public var name: String
        public var maker: String
        public var bytes: Int
        public var state: State
        /// Dictations are written by it.
        public var isChosen: Bool
        /// The languages the user speaks, in the order chosen, then the others it knows.
        public var languages: [SpokenLanguage]
        public var languagesUse: LanguagesUse
        /// It knows what it must about the languages spoken.
        public var isTold: Bool
        /// Apple's model, which iOS keeps: the one language it writes. Nil for a model of Roci's own.
        public var builtInLanguage: String?
        /// How it writes English words among others, for a model that can do both.
        public var script: SpeechScript?

        public init(
            id: String, name: String, maker: String, bytes: Int, state: State, isChosen: Bool,
            languages: [SpokenLanguage], languagesUse: LanguagesUse, isTold: Bool = true,
            builtInLanguage: String? = nil, script: SpeechScript? = nil
        ) {
            self.id = id
            self.name = name
            self.maker = maker
            self.bytes = bytes
            self.state = state
            self.isChosen = isChosen
            self.languages = languages
            self.languagesUse = languagesUse
            self.isTold = isTold
            self.builtInLanguage = builtInLanguage
            self.script = script
        }

        public var isBuiltIn: Bool { builtInLanguage != nil }
        /// The languages spoken that it takes, in the order chosen.
        public var spokenLanguages: [SpokenLanguage] { languages.filter { $0.spoken && $0.supported } }
    }

    /// A dictation its Mac hasn't got yet.
    public struct WaitingDictation: Sendable, Hashable {
        public var dictation: Dictation
        /// The public key of the Mac it is for; nil: the one open now.
        public var computer: String?

        public init(dictation: Dictation, computer: String? = nil) {
            self.dictation = dictation
            self.computer = computer
        }
    }

    /// How long the microphone is kept open between dictations; 0: only while dictating.
    public struct MicMinutes: Sendable, Hashable {
        public var chosen: Int
        public var choices: [Int]

        public init(chosen: Int, choices: [Int]) {
            self.chosen = chosen
            self.choices = choices
        }
    }
#endif
