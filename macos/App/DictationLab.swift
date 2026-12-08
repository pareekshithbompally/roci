#if DEBUG
    import AppKit
    import Client
    import Features
    import SwiftUI
    import UI

    /// Development only (`Roci --dictation-lab [--dark]`): the dictation HUD played through every phase on real glass, over a
    /// page of text, without a microphone: the real panel and voice model on the mock backend, fed timed voice levels.
    /// It prints the HUD's screen rectangle (for `screencapture -R`), runs its takes, and quits. Hex's HUD Lab is the
    /// model (`anomalyco/hex` `src/rune_ui/hud_lab.rs`).
    @MainActor
    enum DictationLab {
        /// How often the lab sends voice levels, s (the backend's band rate), and how long the microphone takes to wake.
        private static let frame = 1.0 / 60
        private static let wake = 0.8
        /// The words the lab's voice says, one every `wordEvery` s.
        private static let sentence = "Ask Priya whether the meter shipment can move to Thursday and what it takes"
            .split(separator: " ").map(String.init)
        private static let wordEvery = 0.3

        static func run() -> Never {
            // Each line out as it's printed, so a recorder reading it gets the HUD's rectangle at once.
            setvbuf(stdout, nil, _IOLBF, 0)
            let app = NSApplication.shared
            app.setActivationPolicy(.accessory)
            // `--dark`: the app in dark appearance, whatever the Mac's.
            if CommandLine.arguments.contains("--dark") { app.appearance = NSAppearance(named: .darkAqua) }
            let client = MockClient()
            client.update { $0.dictationWaitsInTranscribing = true }
            let inserter = PreviewTextInserter()
            let voice = VoiceViewModel(client: client, system: PreviewSystemServices(), inserter: inserter)
            let panel = DictationPanel(voice: voice)
            let backdrop = makeBackdrop(around: panel.frame)
            backdrop.orderFrontRegardless()
            Task {
                let rect = panel.frame
                let top = (NSScreen.screens.first?.frame.maxY ?? rect.maxY) - rect.maxY
                print("hud-rect \(Int(rect.minX)),\(Int(top)),\(Int(rect.width)),\(Int(rect.height))")
                try? await Task.sleep(for: .seconds(1))
                print("take pasted")
                await take(client, voice, speaking: 2.5, working: 1.2, ending: .box)
                try? await Task.sleep(for: .seconds(1.6))
                print("take kept")
                inserter.outcome = .unpasted(.notRead)
                await take(client, voice, speaking: 1.2, working: 0.8, ending: .box)
                try? await Task.sleep(for: .seconds(2.4))
                print("take fail")
                await take(client, voice, speaking: 1.2, working: 0.8, ending: .failed)
                try? await Task.sleep(for: .seconds(1.6))
                print("take cancel")
                await take(client, voice, speaking: 1, working: 0, ending: .cancelled)
                try? await Task.sleep(for: .seconds(1))
                print("done")
                exit(0)
            }
            app.run()
            exit(0)
        }

        /// One dictation: the microphone wakes after a moment (as a headset's does), it listens for `speaking` s to a
        /// voice, then works for `working` s and ends with `ending` (a cancel ends it at once).
        private static func take(
            _ client: MockClient, _ voice: VoiceViewModel, speaking: Double, working: Double, ending: DictationEnding
        ) async {
            await voice.toggleAnywhere()
            guard let id = client.state.dictationId else { return }
            client.send(.dictationStateChanged(id: id, state: .starting, changedAt: Date()))
            try? await Task.sleep(for: .seconds(wake))
            client.send(.dictationStateChanged(id: id, state: .recording, changedAt: Date()))
            let start = Date()
            while Date().timeIntervalSince(start) < speaking {
                let elapsed = Date().timeIntervalSince(start)
                let level = speech(at: elapsed)
                client.sendLevels(DictationLevels(id: id, low: level, middle: level - 4, high: level - 12))
                // A streaming model's words: firm behind, the newest still settling.
                let said = sentence.prefix(Int(elapsed / wordEvery) + 1)
                client.send(
                    .dictationTextChanged(
                        id: id, committed: said.dropLast().joined(separator: " "), tentative: said.last ?? ""))
                try? await Task.sleep(for: .seconds(frame))
            }
            if ending == .cancelled {
                voice.cancel()
                return
            }
            await voice.toggleAnywhere()
            try? await Task.sleep(for: .seconds(working))
            client.update { $0.dictationId = nil }
            client.send(
                .dictationEnded(
                    id: id, ending: ending, failure: ending == .failed ? .transcriptionFailed : nil,
                    text: ending == .box ? "Dictated text" : ""))
        }

        /// A voice's loudness at `time` s, dBFS: phrases of syllables and pauses (Hex's `DotScopeSimulation.demoLoudness`).
        private static func speech(at time: Double) -> Float {
            let phraseLength = 2.4
            let spoken = 1.7
            let phrase = (time / phraseLength).rounded(.down)
            let t = time - phrase * phraseLength
            guard t <= spoken else { return -58 + 28 * 0.04 }
            let shape = pow(max(0, sin(.pi * t / spoken)), 0.4)
            let syllable = 0.5 + 0.5 * sin(2 * .pi * (4.3 + 0.6 * sin(phrase * 1.7)) * t + phrase)
            let stress = 0.75 + 0.25 * sin(2 * .pi * 1.1 * t + 2 * phrase)
            let level = min(1, max(0, 0.08 + 0.82 * shape * pow(syllable, 1.6) * stress))
            return Float(-58 + 28 * level)
        }

        /// A window of text behind the HUD, so the glass has a page to bend.
        private static func makeBackdrop(around rect: NSRect) -> NSWindow {
            let frame = rect.insetBy(dx: -2 * rect.width, dy: -rect.height)
            let window = NSWindow(contentRect: frame, styleMask: [.borderless], backing: .buffered, defer: false)
            window.level = .floating
            window.contentView = NSHostingView(
                rootView: Text(String(repeating: "The quick brown fox jumps over the lazy dog. ", count: 40))
                    .font(Typography.body)
                    .foregroundStyle(Palette.primaryText)
                    .padding(Spacing.large)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                    .background(Palette.page))
            return window
        }
    }
#endif
