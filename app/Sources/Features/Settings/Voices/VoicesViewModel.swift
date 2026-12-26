import Client
import Foundation
import Observation

/// Settings › Default Models › Voice: each engine's voices, and the one being played; `DefaultModelsViewModel` saves the choice.
@Observable @MainActor
public final class VoicesViewModel {
    /// A voice played before it is chosen.
    public struct Sample: Sendable, Hashable {
        let engine: ReadAloudEngine
        let voice: String
    }

    public private(set) var lists: [ReadAloudEngine: VoiceList] = [:]
    /// The engines whose voices are being asked for.
    private var asking: Set<ReadAloudEngine> = []
    /// Why an engine's voices couldn't be read or asked for, the last time.
    public private(set) var failures: [ReadAloudEngine: ClientError] = [:]
    public private(set) var playing: Sample?
    /// Why a voice didn't play, until it is played again.
    public private(set) var sampleFailures: [Sample: String] = [:]

    /// The latest press of Play or Stop: what an earlier one was waiting for no longer counts.
    private var press = 0
    private let client: any BackendClient

    public init(client: any BackendClient) {
        self.client = client
    }

    /// Nothing to show yet: no list, or a company's before its first answer.
    func isLoading(_ engine: ReadAloudEngine) -> Bool {
        guard let list = lists[engine] else { return failures[engine] == nil }
        return list.source == .company(fetchedAt: nil) && asking.contains(engine)
    }

    /// Its voices were read, and there are none to show nor a reason to tell.
    func hasNothing(_ engine: ReadAloudEngine) -> Bool {
        lists[engine]?.voices.isEmpty == true && failures[engine] == nil && !isLoading(engine)
    }

    /// Shows an engine's voices as known, then asks its company for them (Rust: only when the list is a day old).
    func load(_ engine: ReadAloudEngine) async {
        guard asking.insert(engine).inserted else { return }
        defer { asking.remove(engine) }
        do {
            let known = try await client.listVoices(engine: engine)
            lists[engine] = known
            if case .company = known.source {
                try await client.refreshVoices(engine: engine)
                lists[engine] = try await client.listVoices(engine: engine)
            }
            failures[engine] = nil
        } catch {
            fail(engine, error)
        }
    }

    /// An engine's voices as known now, after a choice too: Rust says whether the chosen one is typed or gone.
    func read(_ engine: ReadAloudEngine) async {
        do {
            lists[engine] = try await client.listVoices(engine: engine)
        } catch {
            fail(engine, error)
        }
    }

    private func fail(_ engine: ReadAloudEngine, _ error: any Error) {
        failures[engine] = error as? ClientError ?? ClientError(code: .internal, detail: error.localizedDescription)
    }

    /// Plays a voice, stopping the one before it; pressing the one playing stops it. Nothing is chosen.
    func play(_ sample: Sample) async {
        let wasPlaying = playing == sample
        stop()
        guard !wasPlaying else { return }
        press += 1
        let own = press
        playing = sample
        sampleFailures[sample] = nil
        do {
            try await client.speakSample(engine: sample.engine, voice: sample.voice)
        } catch {
            // One stopped for another voice ends here too: that is no failure.
            if press == own { sampleFailures[sample] = error.localizedDescription }
        }
        if press == own { playing = nil }
    }

    func stop() {
        guard playing != nil else { return }
        press += 1
        playing = nil
        client.stopSpeech()
    }

    /// The voice `saved` names in `engine`: its own, else the engine's default, gone or first; nil when another engine is in use.
    func findChosen(_ saved: ReadAloud, in engine: ReadAloudEngine) -> String? {
        guard saved.engine == engine else { return nil }
        return saved.voice ?? lists[engine]?.gone?.id ?? lists[engine]?.voices.first?.id
    }

    /// The first few voices of an engine, the chosen one always among them.
    func listFirst(_ count: Int, of engine: ReadAloudEngine, chosen: String?) -> [Voice] {
        let voices = lists[engine]?.voices ?? []
        let first = voices.prefix(count)
        guard let picked = voices.first(where: { $0.id == chosen }), !first.contains(picked) else {
            return Array(first)
        }
        return [picked] + first.dropLast()
    }
}
