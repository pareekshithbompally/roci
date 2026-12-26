#if os(iOS)
    import Bindings
    import Client
    import Foundation

    /// `BackendClient` over the backend of the computer this device is paired with.
    public final class RemoteClient: BackendClient {
        let remote: Remote
        /// Where the computer's kept files are copied to.
        private let files: URL

        private init(remote: Remote, files: URL) {
            self.remote = remote
            self.files = files
        }

        /// Starts connecting, and stays connected while the client is held. `saved`: the folder of what shows without it;
        /// `speech`: this device's own, whose dictations go to the computer.
        @concurrent public static func connect(
            to computer: PairedComputer, deviceKey: Data, files: URL, saved: URL, speech: DevicePhoneSpeech?
        ) async throws -> RemoteClient {
            try saved.makePrivateFolder()
            let config = RemoteConfig(
                deviceKey: deviceKey, computerKey: computer.key, addresses: computer.addresses,
                savedFolder: saved.path(percentEncoded: false), speech: speech?.device)
            return RemoteClient(
                remote: try await ClientError.mapping { try await Remote.connect(config: config) }, files: files)
        }

        /// Asks the computer where it can be reached now, and looks there first from the next connection on.
        @concurrent public func refreshReach() async throws -> ComputerReach {
            try await ClientError.mapping { ComputerReach(try await remote.refreshReach()) }
        }

        /// Removes what was saved, for a computer this device leaves.
        @concurrent public func eraseSaved() async { await remote.eraseSaved() }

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

        // MARK: Lifecycle

        /// The computer's features stay on the computer: none runs on this device.
        public func capabilities() -> Capabilities {
            Capabilities(
                appleOnDeviceModel: false, appleSpeech: false, voiceConversation: false, documentReader: false,
                calendar: false, notifications: false, callDetection: false, llamaServer: false,
                localEmbeddingModel: false, systemAudio: false, mcp: false)
        }

        /// The computer's events; each new connection starts with `lagged`, so what is on screen is read again.
        public func events() -> AsyncStream<AppEvent> {
            let remote = remote
            let states = connectionStates()
            return AsyncStream { continuation in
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
                continuation.onTermination = { _ in task.cancel() }
            }
        }

        /// The connection ends when the client is let go.
        public func shutdown() async {}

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

        /// A reply cut off by the connection ends in its error; the computer finishes and saves it.
        private static func reply(_ stream: RemoteChatStream) -> ChatReply {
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
                continuation.onTermination = { _ in task.cancel() }
            }
            return ChatReply(
                sessionId: stream.sessionId(), questionId: stream.questionId(), replyId: stream.replyId(),
                events: events,
                stop: { stream.cancel() })
        }

        // MARK: Files

        /// Where the file is on this device once `fetchFile` has brought it.
        public func fileURL(path: String) -> URL { files.appending(path: path) }

        public func artifactRuntimeFile(name: String) -> Data? { nil }
    }
#endif
