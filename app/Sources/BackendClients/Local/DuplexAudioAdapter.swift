#if os(macOS)
    import Bindings
    import Client

    /// `DuplexAudio` as the backend's callback (ADR 0020, 0043).
    final class DuplexAudioAdapter: Bindings.DuplexAudio {
        private let audio: any Client.DuplexAudio

        init(_ audio: any Client.DuplexAudio) {
            self.audio = audio
        }

        func openEngine(listener: AudioListener) throws {
            if CallbackThread.assertOffMain() != nil {
                throw PlatformError.Failed(message: "called on the main thread")
            }
            try PlatformError.bridging {
                try audio.open(
                    DuplexListener(
                        hear: { listener.hear(pcm: $0) }, endClip: { listener.endClip(clip: $0) },
                        fail: { listener.fail(message: $0) }))
            }
        }

        func play(clip: UInt64, samples: [Float], rate: UInt32) throws {
            if CallbackThread.assertOffMain() != nil {
                throw PlatformError.Failed(message: "called on the main thread")
            }
            try PlatformError.bridging { try audio.play(clip: clip, samples: samples, rate: rate) }
        }

        func pause() { audio.pause() }

        func resume() { audio.resume() }

        func clear() { audio.clear() }

        func getPlayhead() -> Playhead? { audio.playhead().map { Playhead(clip: $0.clip, atMs: $0.atMs) } }

        func setMuted(muted: Bool) { audio.setMuted(muted) }

        func close() { audio.close() }
    }
#endif
