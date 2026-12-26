import Client
import Foundation
import Testing

@testable import Features

/// Settings › Default Models › Voice; which voices there are and which is gone is tested in Rust.
@MainActor @Suite struct VoicesViewModelTests {
    private let grok = MockState.demoVoiceEngine

    // T1: hearing a voice changes the one replies are read in.
    @Test func playingAVoiceChoosesNothing() async throws {
        let client = MockClient.demo()
        let voices = VoicesViewModel(client: client)
        let before = client.state.defaultModels.readAloud
        await voices.play(.init(engine: grok, voice: "leo"))
        #expect(client.state.calls.contains("speakSample"))
        #expect(client.state.defaultModels.readAloud == before)
        #expect(voices.playing == nil)
    }

    // T1: a voice that didn't play says nothing, or its failure sits on another voice.
    @Test func aFailedSampleSaysSoOnItsOwnVoice() async {
        let client = MockClient.demo()
        client.update { $0.failures["speakSample"] = ClientError(code: .provider, detail: "Limit reached") }
        let voices = VoicesViewModel(client: client)
        let leo = VoicesViewModel.Sample(engine: grok, voice: "leo")
        await voices.play(leo)
        #expect(voices.sampleFailures == [leo: "Limit reached"])
        await voices.play(leo)
        #expect(voices.sampleFailures.isEmpty)
    }

    // T1: a voice stopped and played again shows Play while it speaks, as the first press ends late.
    @Test func aVoicePlayedAgainKeepsPlayingWhenTheFirstPressEnds() async {
        let client = MockClient.demo()
        client.update { $0.sampleLengths = [.milliseconds(50), .seconds(60)] }
        let voices = VoicesViewModel(client: client)
        let leo = VoicesViewModel.Sample(engine: grok, voice: "leo")
        let first = Task { await voices.play(leo) }
        while voices.playing == nil { await Task.yield() }
        voices.stop()
        let second = Task { await voices.play(leo) }
        await first.value
        #expect(voices.playing == leo)
        second.cancel()
        await second.value
        #expect(voices.playing == nil)
    }

    // T1: a failure stays on the page after the voices load, or this Mac's is never shown.
    @Test func aFailedListSaysSoUntilItLoads() async {
        let client = MockClient.demo()
        client.update { $0.failures["listVoices"] = ClientError(code: .internal, detail: "No voices") }
        let voices = VoicesViewModel(client: client)
        await voices.load(.systemVoices)
        #expect(VoiceListNote(engine: .systemVoices, voices: voices).failure != nil)
        await voices.load(.systemVoices)
        #expect(voices.failures.isEmpty)
    }

    // T1: the default voice was dropped, and the first one left is ticked as if it were in use.
    @Test func aDroppedDefaultTicksNoOtherVoice() async {
        let client = MockClient.demo()
        client.update {
            $0.voices[grok]?.voices.removeFirst()
            $0.voices[grok]?.gone = Voice(id: "eve", name: "Eve")
        }
        let voices = VoicesViewModel(client: client)
        await voices.load(grok)
        #expect(voices.findChosen(ReadAloud(engine: grok, voice: nil), in: grok) == "eve")
    }

    // T1: a company with no voices leaves its name over nothing, or one that failed says nothing.
    @Test func aCompanyWithNoVoicesHasNothingToShow() async {
        let client = MockClient.demo()
        client.update { $0.voices[grok]?.voices = [] }
        let voices = VoicesViewModel(client: client)
        #expect(!voices.hasNothing(grok))
        await voices.load(grok)
        #expect(voices.hasNothing(grok))
        client.update { $0.failures["refreshVoices"] = ClientError(code: .provider, detail: "Key refused") }
        await voices.load(grok)
        #expect(!voices.hasNothing(grok))
    }

    // T1: with no connection the voices vanish, or nothing says they are old.
    @Test func voicesStayWhenTheirCompanyCantBeAsked() async throws {
        let client = MockClient.demo()
        client.update { $0.failures["refreshVoices"] = ClientError(code: .network, detail: "") }
        let voices = VoicesViewModel(client: client)
        await voices.load(grok)
        let list = try #require(voices.lists[grok])
        #expect(!list.voices.isEmpty && !voices.isLoading(grok))
        let note = VoiceListNote(engine: grok, voices: voices)
        #expect(note.footer == VoiceWords.unrefreshed(list) && note.footer != nil && note.failure == nil)
        // A refused key isn't a lost connection: the page says so.
        client.update { $0.failures["refreshVoices"] = ClientError(code: .provider, detail: "Key refused") }
        await voices.load(grok)
        #expect(VoiceListNote(engine: grok, voices: voices).failure != nil)
    }

    // T1: a voice chosen of another engine is saved with the old engine, or the chosen one is missing from the first few.
    @Test func aVoiceIsSavedWithItsEngine() async {
        let client = MockClient.demo()
        let defaults = DefaultModelsViewModel(client: client, system: PreviewSystemServices())
        let voices = VoicesViewModel(client: client)
        await defaults.load()
        let openai = ReadAloudEngine.model(id: "openai::tts-1")
        await defaults.setReadAloud(openai, voice: "sage")
        #expect(client.state.defaultModels.readAloud.engine == openai)
        #expect(client.state.defaultModels.readAloud.voice == "sage")
        await voices.load(openai)
        let chosen = voices.findChosen(defaults.readAloud, in: openai)
        #expect(voices.listFirst(3, of: openai, chosen: chosen).map(\.id) == ["sage", "alloy", "ash"])
        #expect(voices.findChosen(defaults.readAloud, in: grok) == nil)
    }
}
