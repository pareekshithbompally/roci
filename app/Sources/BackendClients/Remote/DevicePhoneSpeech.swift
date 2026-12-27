#if os(iOS)
    import Bindings
    import Client
    import Foundation

    /// `PhoneSpeech` over the speech engine in this app.
    public final class DevicePhoneSpeech: PhoneSpeech {
        let device: DeviceSpeech

        private init(device: DeviceSpeech) {
            self.device = device
        }

        /// `folder` keeps the models and what waits for the Mac; `resources` holds the files shipped with the app; `apple` is Apple's own model.
        @concurrent public static func open(
            folder: URL, resources: URL, apple: any SpeechRecognizer
        ) async throws -> DevicePhoneSpeech {
            try folder.makePrivateFolder()
            let config = DeviceSpeechConfig(
                folder: folder.path(percentEncoded: false), resources: resources.path(percentEncoded: false))
            return DevicePhoneSpeech(
                device: try await ClientError.mapping {
                    try await DeviceSpeech.open(config: config, appleSpeech: SpeechRecognizerAdapter(apple))
                })
        }

        // MARK: Models

        @concurrent public func listModels() async throws -> [PhoneSpeechModel] {
            try await ClientError.mapping { try await device.listModels().map(PhoneSpeechModel.init) }
        }
        @concurrent public func chooseModel(id: String) async throws {
            try await ClientError.mapping { try await device.chooseModel(id: id) }
        }
        @concurrent public func setLanguageSpoken(code: String, isSpoken: Bool) async throws {
            try await ClientError.mapping { try await device.setLanguageSpoken(code: code, isSpoken: isSpoken) }
        }
        @concurrent public func startModelDownload(id: String) async throws {
            try await ClientError.mapping { try await device.startModelDownload(id: id) }
        }
        public func cancelModelDownload(id: String) throws {
            try ClientError.mapping { try device.cancelModelDownload(id: id) }
        }
        @concurrent public func deleteModel(id: String) async throws {
            try await ClientError.mapping { try await device.deleteModel(id: id) }
        }

        @concurrent public func setScript(_ script: SpeechScript) async throws {
            try await ClientError.mapping { try await device.setSpeechScript(script: script.bindings) }
        }

        // MARK: Dictating

        @concurrent public func startDictation() async throws -> DictationStart {
            DictationStart(try await ClientError.mapping { try await device.startDictation() })
        }
        public func stopDictation(id: String) { stopDictation(id: id, intent: .box) }
        func stopDictation(id: String, intent: DictationIntent) {
            device.stopDictation(id: id, intent: intent.bindings)
        }
        public func cancelDictation(id: String) { device.cancelDictation(id: id) }
        public func getDictationState() -> DictationSnapshot? { device.getDictationState().map(DictationSnapshot.init) }

        public func dictationLevels() -> AsyncStream<DictationLevels> { .reading(device.subscribeLevels()) }

        public func events() -> AsyncStream<AppEvent> {
            let events = device.subscribeEvents()
            return .reading(cancel: { events.cancel() }) { await events.next().map(AppEvent.init) }
        }

        // MARK: The microphone

        @concurrent public func getMicMinutes() async throws -> MicMinutes {
            let minutes = try await ClientError.mapping { try await device.getMicMinutes() }
            return MicMinutes(chosen: Int(minutes.chosen), choices: minutes.choices.map(Int.init))
        }
        @concurrent public func setMicMinutes(_ minutes: Int) async throws {
            try await ClientError.mapping { try await device.setMicMinutes(minutes: UInt32(minutes)) }
        }
        @concurrent public func startMicSession() async throws {
            try await ClientError.mapping { try await device.startMicSession() }
        }
        public func endMicSession() { device.endMicSession() }

        public func micSessionEnds() -> AsyncStream<Date?> {
            let session = device.subscribeMicSession()
            return .reading(cancel: { session.cancel() }) {
                await session.next().map { state in state.endsAt.map(Date.init(unixMs:)) }
            }
        }

        // MARK: Waiting for the Mac

        @concurrent public func listWaitingDictations() async throws -> [WaitingDictation] {
            try await ClientError.mapping {
                try await device.listWaitingDictations().map {
                    WaitingDictation(dictation: Dictation($0.dictation), computer: $0.computer)
                }
            }
        }
        @concurrent public func deleteWaitingDictation(id: String) async throws {
            try await ClientError.mapping { try await device.deleteWaitingDictation(id: id) }
        }

        // MARK: The app's place

        /// It always leaves: an error here is only a model that couldn't be readied again.
        @concurrent public func leaveFront() async { try? await device.leaveFront() }
        public func returnToFront() { device.returnToFront() }
    }

    extension PhoneSpeechModel {
        fileprivate init(_ value: DeviceSpeechModel) {
            self.init(
                id: value.id, name: value.name, maker: value.maker, bytes: Int(value.bytes), state: State(value.state),
                isChosen: value.isChosen,
                languages: value.languages.map(SpokenLanguage.init),
                languagesUse: LanguagesUse(value.languagesUse), isTold: value.isTold,
                builtInLanguage: value.builtInLanguage, script: value.script.map(SpeechScript.init))
        }
    }

    extension PhoneSpeechModel.State {
        fileprivate init(_ value: SpeechModelState) {
            switch value {
            case .missing: self = .missing
            case .partial: self = .partial
            case .downloading: self = .downloading
            case .ready: self = .ready
            }
        }
    }

    extension Dictation {
        fileprivate init(_ value: SpokenDictation) {
            self.init(
                id: value.id, text: value.text, createdAt: Date(unixMs: value.createdAt),
                durationMs: value.durationMs.map { Int($0) })
        }
    }

    extension URL {
        /// Made out of backups, and locked by iOS until the first unlock after a restart; its files take that from it.
        func makePrivateFolder() throws {
            try FileManager.default.createDirectory(
                at: self, withIntermediateDirectories: true,
                attributes: [.protectionKey: FileProtectionType.completeUntilFirstUserAuthentication])
            var folder = self
            var values = URLResourceValues()
            values.isExcludedFromBackup = true
            try folder.setResourceValues(values)
        }
    }
#endif
