import Client
import Foundation
import Testing

@testable import Features

/// Dictation in the composer on MockClient's scripted session (which hears "Dictated text").
@MainActor @Suite struct VoiceViewModelTests {
    /// Lets the events in flight arrive, until `condition` holds.
    private func until(_ condition: () -> Bool) async {
        for _ in 0..<1_000 where !condition() { await Task.yield() }
    }

    private func recording(_ client: MockClient, draft: String = "Hi") async -> (VoiceViewModel, ChatViewModel) {
        let voice = VoiceViewModel(client: client, system: PreviewSystemServices())
        let chat = ChatViewModel(client: client)
        chat.draft = draft
        await voice.start(into: chat)
        await until { voice.phase == .recording && !voice.committed.isEmpty }
        return (voice, chat)
    }

    // T1
    @Test func stopPutsTheWordsInTheBoxAfterTheDraft() async {
        let (voice, chat) = await recording(MockClient())
        voice.stop(.box)
        await until { voice.ending != nil }
        #expect(voice.ending == .box)
        #expect(chat.draft == "Hi Dictated text")
        #expect(chat.turns.isEmpty)
        #expect(voice.committed == "Dictated text")
    }

    // T2
    @Test func sendSendsTheDraftWithTheWords() async {
        let (voice, chat) = await recording(MockClient())
        voice.stop(.send)
        #expect(voice.exit == .lift)
        await until { voice.ending != nil }
        #expect(voice.ending == .send)
        #expect(!voice.isActive)
        #expect(chat.turns.first?.text == "Hi Dictated text")
        #expect(chat.draft.isEmpty)
    }

    // T3
    @Test func nothingHeardOrAFailureShowsItsMessageAndLeavesTheDraft() async {
        for ending in [DictationEnding.empty, .failed] {
            let client = MockClient()
            client.update {
                $0.dictationText = ending == .empty ? "" : "Dictated text"
                $0.dictationWaitsInTranscribing = ending == .failed
            }
            let voice = VoiceViewModel(client: client, system: PreviewSystemServices())
            let chat = ChatViewModel(client: client)
            chat.draft = "Hi"
            await voice.start(into: chat)
            await until { voice.phase == .recording }
            let id = client.state.dictationId
            voice.stop(.send)
            if ending == .failed, let id { client.send(.dictationEnded(id: id, ending: .failed, text: "")) }
            await until { voice.ending != nil }
            #expect(voice.ending == ending)
            #expect(voice.phase == (ending == .empty ? .empty : .failed))
            #expect(voice.isActive, "the pill holds to show its message")
            #expect(chat.draft == "Hi")
            #expect(chat.turns.isEmpty)
        }
    }

    // T4
    @Test func cancelLeavesTheDraftUntouched() async {
        let client = MockClient()
        let (voice, chat) = await recording(client)
        voice.cancel()
        await until { client.state.dictationId == nil }
        #expect(!voice.isActive)
        #expect(voice.ending == .cancelled)
        #expect(chat.draft == "Hi")
    }

    // T5
    @Test func cancelWhileStartingStopsTheDictationItStarts() async {
        let client = MockClient()
        let voice = VoiceViewModel(client: client, system: PreviewSystemServices())
        let chat = ChatViewModel(client: client)
        let starting = Task { await voice.start(into: chat) }
        await Task.yield()
        #expect(voice.isActive)
        voice.cancel()
        await starting.value
        await until { client.state.dictationId == nil }
        #expect(client.state.dictationId == nil, "the microphone is released")
        #expect(!voice.isActive)
        #expect(voice.ending == .cancelled)
        #expect(chat.draft.isEmpty)
    }

    // T6
    @Test func cancelWhileTranscribingDropsTheWordsEvenWhenTheyArriveLate() async {
        let client = MockClient()
        client.update { $0.dictationWaitsInTranscribing = true }
        let (voice, chat) = await recording(client)
        let id = client.state.dictationId
        voice.stop(.box)
        await until { voice.phase == .transcribing }
        voice.cancel()
        if let id { client.send(.dictationEnded(id: id, ending: .box, text: "late")) }
        await until { false }
        #expect(!voice.isActive)
        #expect(voice.ending == .cancelled)
        #expect(chat.draft == "Hi")
    }

    // T7
    @Test func switchStopsTheRecordingThenDictates() async {
        let client = MockClient()
        let shell = ShellViewModel(client: client, appName: "App")
        let chat = ChatViewModel(client: client)
        await shell.startRecording(title: "Standup")
        await shell.voice.start(into: chat)
        #expect(shell.voice.micSwitch?.holder == .meeting)
        #expect(!shell.voice.isActive)
        await shell.voice.confirmSwitch()
        #expect(client.state.recorder.meetingId == nil)
        #expect(client.state.dictationId != nil)
        #expect(shell.voice.isActive)
    }

    // T8
    @Test func switchCancelsTheDictationThenRecordsAndCancelChangesNothing() async {
        let client = MockClient()
        let shell = ShellViewModel(client: client, appName: "App")
        await shell.voice.start(into: ChatViewModel(client: client))
        await shell.startRecording(title: "Standup")
        #expect(shell.voice.micSwitch?.holder == .dictation)
        #expect(shell.notice == nil)
        shell.voice.dismissSwitch()
        #expect(client.state.dictationId != nil)
        #expect(client.state.recorder.meetingId == nil)
        await shell.startRecording(title: "Standup")
        await shell.voice.confirmSwitch()
        #expect(client.state.dictationId == nil)
        #expect(client.state.recorder.meetingId != nil)
        #expect(!shell.voice.isActive)
    }

    // T9: the system-wide shortcut dictates into the app in front, on the HUD, not the composer's pill. Words that
    // can't be pasted are said to be kept; pasted ones aren't.
    @Test func anywhereDictationPastesIntoItsAppOrSaysWhereTheWordsAreKept() async {
        for outcome in [InsertOutcome.pasted, .unpasted(.notRead)] {
            let client = MockClient()
            let inserter = PreviewTextInserter()
            inserter.outcome = outcome
            let voice = VoiceViewModel(client: client, system: PreviewSystemServices(), inserter: inserter)
            await voice.toggleAnywhere()
            await until { voice.phase == .recording && !voice.committed.isEmpty }
            #expect(voice.isHUDUp)
            #expect(!voice.isPillUp)
            #expect(voice.isCapturingAnywhere)
            await voice.toggleAnywhere()
            await until { !inserter.inserted.isEmpty && voice.ending != nil }
            await until { client.state.calls.contains("noteDictationUnpasted") }
            #expect(inserter.inserted == ["Dictated text"])
            #expect(client.state.calls.contains("noteDictationUnpasted") == (outcome != .pasted))
            // The HUD stays up to show where the words went.
            #expect(voice.delivered == outcome)
            #expect(voice.isHUDUp)
        }
    }

    // T10: without Accessibility the shortcut asks for it and starts nothing.
    @Test func anywhereWithoutAccessibilityAsksInsteadOfStarting() async {
        let client = MockClient()
        let system = PreviewSystemServices()
        system.permissions[.accessibility] = .askable
        let inserter = PreviewTextInserter()
        let voice = VoiceViewModel(client: client, system: system, inserter: inserter)
        await voice.toggleAnywhere()
        #expect(!voice.isActive)
        #expect(client.state.dictationId == nil)
        #expect(system.permissions[.accessibility] == .allowed, "macOS's request was shown")
    }
}
