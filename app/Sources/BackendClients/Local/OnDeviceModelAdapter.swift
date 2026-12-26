#if os(macOS)
    import Bindings
    import Client

    /// `OnDeviceModel` as the backend's `AppleOnDeviceModel` callback (ADR 0020).
    final class OnDeviceModelAdapter: AppleOnDeviceModel {
        private let model: any OnDeviceModel

        init(_ model: any OnDeviceModel) {
            self.model = model
        }

        func availability() -> AppleAvailability {
            CallbackThread.assertOffMain()
            return switch model.availability() {
            case .available: .available
            case .deviceNotEligible: .deviceNotEligible
            case .appleIntelligenceOff: .appleIntelligenceOff
            case .modelNotReady: .modelNotReady
            case .unsupportedSystem: .unsupportedSystem
            case .unknown: .unknown
            }
        }

        func contextSize() -> UInt64 {
            CallbackThread.assertOffMain()
            return UInt64(max(0, model.contextSize()))
        }

        func generate(requestId: UInt64, instructions: String, prompt: String, schema: String?) throws -> String {
            if CallbackThread.assertOffMain() != nil {
                throw AppleModelError.Failed(detail: "called on the main thread")
            }
            let model = model
            return try bridging {
                try BlockingCall.run {
                    try await model.generate(
                        requestId: requestId, instructions: instructions, prompt: prompt, schema: schema)
                }
            }
        }

        func stream(requestId: UInt64, request: AppleChatRequest, sink: AppleTextSink) throws {
            if CallbackThread.assertOffMain() != nil {
                throw AppleModelError.Failed(detail: "called on the main thread")
            }
            let model = model
            let turns = request.turns.map {
                OnDeviceTurn(role: $0.role == .user ? .user : .assistant, text: $0.text)
            }
            let instructions = request.instructions
            try bridging {
                try BlockingCall.run {
                    try await model.stream(requestId: requestId, instructions: instructions, turns: turns) { piece in
                        sink.sendPiece(piece: piece)
                    }
                }
            }
        }

        func cancel(requestId: UInt64) {
            CallbackThread.assertOffMain()
            model.cancel(requestId: requestId)
        }

        private func bridging<T>(_ call: () throws -> T) throws -> T {
            do {
                return try call()
            } catch let error as OnDeviceModelError {
                switch error {
                case .contextWindow(let detail): throw AppleModelError.ContextWindow(detail: detail)
                case .refused(let detail): throw AppleModelError.Refused(detail: detail)
                case .unavailable(let detail): throw AppleModelError.Unavailable(detail: detail)
                case .timeout(let detail): throw AppleModelError.Timeout(detail: detail)
                case .failed(let detail): throw AppleModelError.Failed(detail: detail)
                }
            } catch {
                throw AppleModelError.Failed(detail: String(describing: error))
            }
        }
    }
#endif
