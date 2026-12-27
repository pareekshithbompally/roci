#if os(iOS)
    import Foundation

    /// Sample speech to text for previews and `--mock`: what it is made with, and nothing that listens.
    public struct MockPhoneSpeech: PhoneSpeech {
        private let models: [PhoneSpeechModel]
        private let waiting: [Dictation]

        public init(models: [PhoneSpeechModel] = Self.sampleModels, waiting: [Dictation] = Self.sampleWaiting) {
            self.models = models
            self.waiting = waiting
        }

        public static let sampleModels = [
            PhoneSpeechModel(
                id: "apple", name: "Apple Speech", maker: "", bytes: 0, state: .ready, isChosen: false,
                languages: [.init(code: "en", isSpoken: true), .init(code: "es", isSpoken: false)],
                needsLanguages: true, builtInLanguage: "en"),
            PhoneSpeechModel(
                id: "parakeet", name: "Parakeet", maker: "nvidia", bytes: 731_000_000, state: .ready, isChosen: true,
                languages: [.init(code: "en", isSpoken: true)]),
            PhoneSpeechModel(
                id: "whisper", name: "Whisper Small", maker: "openai", bytes: 270_000_000, state: .partial,
                isChosen: false,
                languages: ["en", "es", "fr", "de", "hi", "ja"].map { .init(code: $0, isSpoken: $0 == "en") }),
            PhoneSpeechModel(
                id: "indic", name: "Indic Transcribe Flex", maker: "ai4bharat", bytes: 1_410_000_000, state: .ready,
                isChosen: false,
                languages: [.init(code: "hi", isSpoken: true), .init(code: "te", isSpoken: false)],
                needsLanguages: true, script: .mixed),
        ]
        public static let sampleWaiting = [
            Dictation(id: "d1", text: "Move the design review to Thursday and tell Priya.", createdAt: .now)
        ]

        public func listModels() async throws -> [PhoneSpeechModel] { models }
        public func chooseModel(id: String) async throws {}
        public func setLanguageSpoken(code: String, isSpoken: Bool) async throws {}
        public func setScript(_ script: SpeechScript) async throws {}
        public func startModelDownload(id: String) async throws {}
        public func cancelModelDownload(id: String) throws {}
        public func deleteModel(id: String) async throws {}
        public func startDictation() async throws -> DictationStart { .started(id: "d2") }
        public func stopDictation(id: String) {}
        public func cancelDictation(id: String) {}
        public func getDictationState() -> DictationSnapshot? { nil }
        public func dictationLevels() -> AsyncStream<DictationLevels> { AsyncStream { $0.finish() } }
        public func events() -> AsyncStream<AppEvent> { AsyncStream { $0.finish() } }
        public func getMicMinutes() async throws -> MicMinutes { MicMinutes(chosen: 15, choices: [0, 5, 15, 30, 60]) }
        public func setMicMinutes(_ minutes: Int) async throws {}
        public func startMicSession() async throws {}
        public func endMicSession() {}
        public func micSessionEnds() -> AsyncStream<Date?> { AsyncStream { $0.finish() } }
        public func listWaitingDictations() async throws -> [WaitingDictation] {
            waiting.map { WaitingDictation(dictation: $0) }
        }
        public func deleteWaitingDictation(id: String) async throws {}
        public func leaveFront() async {}
        public func returnToFront() {}
    }
#endif
