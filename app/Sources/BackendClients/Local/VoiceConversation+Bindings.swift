#if os(macOS)
    import Bindings
    import Client

    extension Client.ConversationInput {
        var bindings: Bindings.ConversationInput {
            Bindings.ConversationInput(sessionId: sessionId, meetingId: meetingId)
        }
    }

    extension Client.ConversationStart {
        init(_ value: Bindings.ConversationStart) {
            switch value {
            case .started(let conversation): self = .started(VoiceConversation(conversation))
            case .missingPermission(let kind, let state):
                self = .missingPermission(kind: PermissionKind(kind), state: PermissionState(state))
            }
        }
    }

    extension VoiceConversation {
        /// Its events are read to the last one: stopping the reader early ends the conversation.
        init(_ stream: Bindings.ConversationStream) {
            let events = AsyncStream<Client.ConversationEvent> { continuation in
                let task = Task {
                    while let event = await stream.next() {
                        continuation.yield(Client.ConversationEvent(event))
                    }
                    continuation.finish()
                }
                continuation.onTermination = { termination in
                    if case .cancelled = termination { stream.end() }
                    task.cancel()
                }
            }
            self.init(
                id: stream.id(), events: events, levels: .reading(stream.levels()),
                setMuted: { stream.setMuted(muted: $0) }, end: { stream.end() })
        }
    }

    extension AsyncStream where Element == Client.DictationLevels {
        /// Newest only: a reader that falls behind gets the latest reading.
        static func reading(_ stream: Bindings.DictationLevelsStream) -> Self {
            AsyncStream(bufferingPolicy: .bufferingNewest(1)) { continuation in
                let task = Task {
                    while let levels = await stream.next() {
                        continuation.yield(Client.DictationLevels(levels))
                    }
                    continuation.finish()
                }
                continuation.onTermination = { _ in
                    task.cancel()
                    stream.cancel()
                }
            }
        }
    }

    extension Client.ConversationState {
        init(_ value: Bindings.ConversationState) {
            switch value {
            case .starting: self = .starting
            case .listening: self = .listening
            case .thinking: self = .thinking
            case .speaking: self = .speaking
            case .needsApproval: self = .needsApproval
            case .ended: self = .ended
            }
        }
    }

    extension Client.ConversationEvent {
        init(_ value: Bindings.ConversationEvent) {
            switch value {
            case .stateChanged(let state): self = .stateChanged(Client.ConversationState(state))
            case .wordsHeard(let text): self = .wordsHeard(text)
            case .asked(let sessionId, let questionId, let replyId, let text):
                self = .asked(sessionId: sessionId, questionId: questionId, replyId: replyId, text: text)
            case .voiceAwaited(let replyId): self = .voiceAwaited(replyId: replyId)
            case .replyHeard(let replyId, let text): self = .replyHeard(replyId: replyId, text: text)
            case .approvalNeeded(let request): self = .approvalNeeded(McpApprovalRequest(request))
            case .approvalWithdrawn(let callId): self = .approvalWithdrawn(callId: callId)
            case .replyEnded(let replyId): self = .replyEnded(replyId: replyId)
            case .voiceChanged: self = .voiceChanged
            case .ended(let error): self = .ended(error.map(ClientError.init))
            }
        }
    }
#endif
