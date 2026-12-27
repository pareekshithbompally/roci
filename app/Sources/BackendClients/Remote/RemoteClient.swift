#if os(iOS)
    import Bindings
    import Client
    import Foundation
    import Synchronization

    /// `BackendClient` over the backend of the computer this device is paired with.
    public final class RemoteClient: BackendClient, ComputerLink {
        let remote: Remote
        /// Where the computer's kept files are copied to.
        private let files: URL
        /// This device's own speech: dictations are heard here, whoever writes them.
        let speech: DevicePhoneSpeech?
        /// The microphone and speaker conversations go through.
        private let audio: any DuplexAudio
        /// The computer takes this device's sound, as it last said; nil until it has, as nearly every one does.
        private let takesSound = Mutex<Bool?>(nil)

        private init(remote: Remote, files: URL, speech: DevicePhoneSpeech?, audio: any DuplexAudio) {
            self.remote = remote
            self.files = files
            self.speech = speech
            self.audio = audio
            // The computer may have newer ones since the last time.
            try? FileManager.default.removeItem(at: runtimeFiles)
        }

        /// What artifacts' pages load, copied here the first time one does.
        private var runtimeFiles: URL { files.appending(path: "runtime", directoryHint: .isDirectory) }

        /// Starts connecting, and stays connected while the client is held. `saved`: the folder of what shows without it;
        /// `speech`: this device's own, whose dictations go to the computer; `audio`: its microphone and speaker in one.
        @concurrent public static func connect(
            to computer: PairedComputer, deviceKey: Data, files: URL, saved: URL, speech: DevicePhoneSpeech?,
            audio: any DuplexAudio
        ) async throws -> RemoteClient {
            try saved.makePrivateFolder()
            let config = RemoteConfig(
                deviceKey: deviceKey, computerKey: computer.key, addresses: computer.addresses,
                savedFolder: saved.path(percentEncoded: false), speech: speech?.device)
            return RemoteClient(
                remote: try await ClientError.mapping { try await Remote.connect(config: config) }, files: files,
                speech: speech, audio: audio)
        }

        /// Asks the computer where it can be reached now, and looks there first from the next connection on.
        @concurrent public func refreshReach() async throws -> ComputerReach {
            try await ClientError.mapping { ComputerReach(try await remote.refreshReach()) }
        }

        /// Asks what the computer can do through this device; what it said last stays while it can't answer.
        @concurrent public func learnCapabilities() async {
            guard let can = try? await remote.capabilities() else { return }
            takesSound.withLock { $0 = can.deviceSound }
        }

        private var hearsComputer: Bool { takesSound.withLock { $0 } ?? true }

        /// Ends this computer's turn for good, before another's: nothing more goes to it or is saved from it, and the
        /// dictations it hasn't got wait for it alone. What is saved stays.
        @concurrent public func leave() async throws { try await ClientError.mapping { try await remote.leave() } }

        /// The app came back or the network changed: check the connection now.
        public func wake() { remote.wake() }

        /// The app stays running in the background, for the microphone: no connection is held until `wake`.
        public func rest() { remote.rest() }

        /// How the connection stands: now, then each change.
        public func connectionStates() -> AsyncStream<ConnectionState> {
            let stream = remote.subscribeState()
            return AsyncStream { continuation in
                let task = Task {
                    while !Task.isCancelled, let state = await stream.next() {
                        continuation.yield(ConnectionState(state))
                    }
                    continuation.finish()
                }
                continuation.onTermination = { _ in task.cancel() }
            }
        }

        public func isConnectedAway() -> Bool { remote.isConnectedAway() }

        @concurrent public func checkAway() async -> Bool { (try? await remote.checkAway()) != nil }

        // MARK: Lifecycle

        /// The computer's features stay on the computer: only talking with it comes through this device.
        public func capabilities() -> Capabilities {
            Capabilities(
                appleOnDeviceModel: false, appleSpeech: false, voiceConversation: hearsComputer,
                documentReader: false, calendar: false, notifications: false, callDetection: false, llamaServer: false,
                localEmbeddingModel: false, systemAudio: false, mcp: false)
        }

        /// The computer's events, and this device's dictations'; each new connection starts with `lagged`, so what is on
        /// screen is read again.
        public func events() -> AsyncStream<AppEvent> {
            let remote = remote
            let states = connectionStates()
            let own = speech?.events()
            return AsyncStream { continuation in
                let hearing = own.map { own in
                    Task { for await event in own where event.isOfDictating { continuation.yield(event) } }
                }
                let task = Task {
                    for await state in states where state == .connected {
                        guard let events = try? await remote.subscribeEvents() else { continue }
                        continuation.yield(.lagged(missed: 0))
                        // Cancelling the task alone doesn't end a wait for the next event.
                        await withTaskCancellationHandler {
                            while let event = await events.next() { continuation.yield(AppEvent(event)) }
                        } onCancel: {
                            events.cancel()
                        }
                    }
                    continuation.finish()
                }
                continuation.onTermination = { _ in
                    task.cancel()
                    hearing?.cancel()
                }
            }
        }

        /// The connection ends when the client is let go.
        @discardableResult public func shutdown() async -> Bool { true }

        // MARK: Talking and dictating

        /// The computer talks; its ears and voice are this device's.
        @concurrent public func startConversation(_ input: ConversationInput) async throws -> ConversationStart {
            try await ClientError.mapping {
                ConversationStart(
                    try await remote.startConversation(input: input.bindings, audio: DuplexAudioAdapter(audio)))
            }
        }

        /// The computer writes it, or this device whenever the computer can't.
        @concurrent public func startDictation() async throws -> DictationStart {
            // An older computer never could: that is nothing to tell the user of.
            if !hearsComputer, let speech { return try await speech.startDictation() }
            return try await ClientError.mapping { DictationStart(try await remote.startDictation()) }
        }
        public func stopDictation(id: String, intent: DictationIntent) {
            speech?.stopDictation(id: id, intent: intent)
        }
        public func cancelDictation(id: String) { speech?.cancelDictation(id: id) }
        public func getDictationState() async -> DictationSnapshot? { speech?.getDictationState() }
        public func dictationLevels() -> AsyncStream<DictationLevels> {
            speech?.dictationLevels() ?? AsyncStream { $0.finish() }
        }

        // MARK: Chat

        @concurrent public func streamChat(_ input: ChatInput) async throws -> ChatReply {
            Self.reply(try await ClientError.mapping { try await remote.streamChat(input: input.bindings) })
        }

        @concurrent public func retryReply(sessionId: String, reasoningEffort: ReasoningEffort) async throws
            -> ChatReply
        {
            Self.reply(
                try await ClientError.mapping {
                    try await remote.retryReply(sessionId: sessionId, reasoningEffort: reasoningEffort.bindings)
                })
        }

        @concurrent public func joinReply(sessionId: String) async throws -> ChatReply? {
            try await ClientError.mapping { try await remote.joinReply(sessionId: sessionId) }.map { stream in
                Self.reply(stream) { [remote] in Task { try? await remote.stopReply(sessionId: sessionId) } }
            }
        }

        /// A reply cut off by the connection ends in its error; the computer finishes and saves it. `stopJoined`: another
        /// window or device asked for it.
        private static func reply(_ stream: RemoteChatStream, stopJoined: (@Sendable () -> Void)? = nil) -> ChatReply {
            let events = AsyncThrowingStream<ChatEvent, any Error> { continuation in
                let task = Task {
                    do {
                        while let event = try await ClientError.mapping({ try await stream.next() }) {
                            continuation.yield(ChatEvent(event))
                        }
                        continuation.finish()
                    } catch {
                        continuation.finish(throwing: error)
                    }
                }
                continuation.onTermination = { _ in
                    task.cancel()
                    // Left, a joined reply goes on: only its way here ends.
                    if stopJoined != nil { stream.cancel() }
                }
            }
            return ChatReply(
                sessionId: stream.sessionId(), questionId: stream.questionId(), replyId: stream.replyId(),
                written: stream.written().map(ChatEvent.init), events: events,
                stop: stopJoined ?? { stream.cancel() })
        }

        // MARK: Files

        /// Where the file is on this device once `bringFile` has brought it.
        public func fileURL(path: String) -> URL { files.appending(path: path) }

        /// One that can't come now is asked for again the next time it is shown.
        @concurrent public func bringFile(_ url: URL) async {
            let (file, root) = (url.path(percentEncoded: false), files.path(percentEncoded: false))
            guard file.hasPrefix(root), !FileManager.default.fileExists(atPath: file) else { return }
            let path = String(file.dropFirst(root.count).drop { $0 == "/" })
            try? await remote.fetchFile(path: path, destination: file)
        }

        @concurrent public func artifactRuntimeFile(name: String) async -> Data? {
            let kept = runtimeFiles.appending(path: name)
            if let data = try? Data(contentsOf: kept, options: .mappedIfSafe) { return data }
            guard let data = try? await remote.fetchRuntimeFile(name: name) else { return nil }
            try? FileManager.default.createDirectory(at: runtimeFiles, withIntermediateDirectories: true)
            try? data.write(to: kept, options: .atomic)
            return data
        }
    }

    extension AppEvent {
        /// About the dictation under way, not what is kept of one.
        fileprivate var isOfDictating: Bool {
            switch self {
            case .dictationStateChanged, .dictationTextChanged, .dictationLiveLost, .dictationTakenOver,
                .dictationEnded,
                .lagged:
                true
            default: false
            }
        }
    }
#endif
