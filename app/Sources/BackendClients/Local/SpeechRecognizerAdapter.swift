#if os(macOS)
    import Bindings
    import Client

    /// `SpeechRecognizer` as the backend's `AppleSpeech` callback (ADR 0020).
    final class SpeechRecognizerAdapter: Bindings.AppleSpeech {
        private let recognizer: any SpeechRecognizer

        init(_ recognizer: any SpeechRecognizer) {
            self.recognizer = recognizer
        }

        func getStatus(language: String) throws -> Bindings.AppleSpeechStatus {
            if CallbackThread.assertOffMain() != nil {
                throw AppleSpeechError.Failed(message: "called on the main thread")
            }
            let recognizer = recognizer
            return try bridging { try BlockingCall.run { try await recognizer.status(language: language).bindings } }
        }

        func requestAccess() throws -> Bool {
            if CallbackThread.assertOffMain() != nil {
                throw AppleSpeechError.Failed(message: "called on the main thread")
            }
            let recognizer = recognizer
            return try bridging { try BlockingCall.run { try await recognizer.requestAccess() } }
        }

        func prepareLanguage(language: String) throws {
            if CallbackThread.assertOffMain() != nil {
                throw AppleSpeechError.Failed(message: "called on the main thread")
            }
            let recognizer = recognizer
            try bridging { try BlockingCall.run { try await recognizer.prepareLanguage(language) } }
        }

        func transcribeFile(path: String, language: String) throws -> Bindings.Timed {
            if CallbackThread.assertOffMain() != nil {
                throw AppleSpeechError.Failed(message: "called on the main thread")
            }
            let recognizer = recognizer
            return try bridging {
                try BlockingCall.run { try await recognizer.transcribeFile(path: path, language: language).bindings }
            }
        }

        func startLive(streamId: UInt32, language: String) throws {
            if CallbackThread.assertOffMain() != nil {
                throw AppleSpeechError.Failed(message: "called on the main thread")
            }
            let recognizer = recognizer
            try bridging {
                try BlockingCall.run { try await recognizer.startLive(streamId: streamId, language: language) }
            }
        }

        func feedLive(streamId: UInt32, pcm: [Float]) throws -> Bindings.LiveText {
            if CallbackThread.assertOffMain() != nil {
                throw AppleSpeechError.Failed(message: "called on the main thread")
            }
            let recognizer = recognizer
            return try bridging {
                try BlockingCall.run { try await recognizer.feedLive(streamId: streamId, pcm: pcm).bindings }
            }
        }

        func finishLive(streamId: UInt32) throws -> String {
            if CallbackThread.assertOffMain() != nil {
                throw AppleSpeechError.Failed(message: "called on the main thread")
            }
            let recognizer = recognizer
            return try bridging { try BlockingCall.run { try await recognizer.finishLive(streamId: streamId) } }
        }

        func cancelLive(streamId: UInt32) {
            CallbackThread.assertOffMain()
            recognizer.cancelLive(streamId: streamId)
        }

        private func bridging<T>(_ call: () throws -> T) throws -> T {
            do {
                return try call()
            } catch let error as SpeechRecognizerError {
                switch error {
                case .unavailable(let message): throw AppleSpeechError.Unavailable(message: message)
                case .timeout: throw AppleSpeechError.Timeout
                case .notAuthorized: throw AppleSpeechError.NotAuthorized
                case .modelNotReady: throw AppleSpeechError.ModelNotReady
                case .unsupportedLanguage: throw AppleSpeechError.UnsupportedLanguage
                case .failed(let message): throw AppleSpeechError.Failed(message: message)
                }
            } catch {
                throw AppleSpeechError.Failed(message: String(describing: error))
            }
        }
    }
#endif
