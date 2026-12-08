import Client
import Foundation
import Testing
import UI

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

    // T2 (F9): Send sends the draft with the words only once the pill reports it has gone, so the message never
    // races the pill.
    @Test func sendWaitsForThePillToLeave() async {
        let (voice, chat) = await recording(MockClient())
        voice.stop(.send)
        #expect(voice.exit == .lift)
        await until { voice.ending != nil }
        #expect(voice.ending == .send)
        #expect(!voice.isActive)
        #expect(chat.turns.isEmpty, "nothing is sent while the pill is leaving")
        #expect(chat.draft == "Hi")
        voice.pillGone()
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
            if ending == .failed, let id {
                client.send(.dictationEnded(id: id, ending: .failed, failure: .transcriptionFailed, text: ""))
            }
            await until { voice.ending != nil }
            #expect(voice.ending == ending)
            #expect(voice.phase == (ending == .empty ? .empty : .failed))
            #expect(voice.isActive, "the pill holds to show its message")
            #expect(chat.draft == "Hi")
            #expect(chat.turns.isEmpty)
        }
    }

    // T4 (F10): a cancel leaves the draft untouched and ends the line on the processing stage.
    @Test func cancelLeavesTheDraftUntouchedAndEndsOnProcessing() async {
        let client = MockClient()
        let (voice, chat) = await recording(client)
        voice.cancel()
        await until { client.state.dictationId == nil }
        #expect(!voice.isActive)
        #expect(voice.ending == .cancelled)
        #expect(HorizonView.Stage(voice.phase) == .processing)
        #expect(chat.draft == "Hi")
    }

    // T5 (F3): Cancel while start is held ends it Cancelled at once and cancels the id start then returns; events of
    // another dictation never reach the one on screen.
    @Test func cancelWhileStartIsHeldCancelsThatIdAndForeignEventsAreIgnored() async {
        let client = MockClient()
        client.update { $0.dictationHoldsStart = true }
        let voice = VoiceViewModel(client: client, system: PreviewSystemServices())
        let chat = ChatViewModel(client: client)
        let starting = Task { await voice.start(into: chat) }
        await until { client.state.dictationId != nil }
        voice.cancel()
        #expect(voice.ending == .cancelled)
        #expect(!voice.isActive)
        client.releaseStart()
        await starting.value
        #expect(client.state.calls.contains("cancelDictation"))
        #expect(client.state.dictationId == nil, "the id start returned was cancelled")
        #expect(chat.draft.isEmpty)

        client.update { $0.dictationHoldsStart = false }
        let (other, _) = await recording(client)
        client.send(.dictationTextChanged(id: "foreign", committed: "Not mine", tentative: ""))
        client.send(.dictationEnded(id: "foreign", ending: .box, failure: nil, text: "Not mine"))
        await until { false }
        #expect(other.committed == "Dictated text")
        #expect(other.ending == nil)
        #expect(other.phase == .recording)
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
        if let id { client.send(.dictationEnded(id: id, ending: .box, failure: nil, text: "late")) }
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

    // T8 (F6): Switch from a dictation starts the recording only after that dictation's Ended (the microphone is
    // free then); Cancel changes nothing.
    @Test func switchRecordsOnlyAfterTheDictationHasEnded() async {
        let client = MockClient()
        let shell = ShellViewModel(client: client, appName: "App")
        await shell.voice.start(into: ChatViewModel(client: client))
        let id = client.state.dictationId
        await shell.startRecording(title: "Standup")
        #expect(shell.voice.micSwitch?.holder == .dictation)
        shell.voice.dismissSwitch()
        #expect(client.state.dictationId == id)
        #expect(client.state.recorder.meetingId == nil)
        await shell.startRecording(title: "Standup")
        // The backend frees the microphone late: its Ended comes only when the test sends it.
        client.update { $0.dictationId = nil }
        let switching = Task { await shell.voice.confirmSwitch() }
        await until { false }
        #expect(!shell.voice.isActive)
        #expect(client.state.recorder.meetingId == nil, "no start before the dictation's Ended")
        if let id { client.send(.dictationEnded(id: id, ending: .cancelled, failure: nil, text: "")) }
        await switching.value
        #expect(client.state.recorder.meetingId != nil)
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

    // T11 (F1): leaving the chat that started the dictation cancels it; leaving another chat doesn't.
    @Test func leavingTheOwningChatCancelsAndLeavingAnotherDoesNot() async {
        let client = MockClient()
        let (voice, chat) = await recording(client)
        voice.leave(ChatViewModel(client: client))
        #expect(voice.isActive)
        #expect(voice.ending == nil)
        voice.leave(chat)
        await until { client.state.dictationId == nil }
        #expect(client.state.dictationId == nil, "the microphone is released")
        #expect(voice.ending == .cancelled)
        #expect(chat.draft == "Hi")
    }

    // T12 (F2): the pill shows only in the composer of the chat that started it, and in no chat for another app.
    @Test func thePillShowsOnlyInTheOwningChat() async {
        let client = MockClient()
        let (voice, chat) = await recording(client)
        let other = ChatViewModel(client: client)
        #expect(voice.isShowing(in: chat))
        #expect(!voice.isShowing(in: other))
        voice.cancel()
        let anywhere = VoiceViewModel(client: client, system: PreviewSystemServices(), inserter: PreviewTextInserter())
        await anywhere.toggleAnywhere()
        #expect(anywhere.isHUDUp)
        #expect(!anywhere.isShowing(in: chat))
    }

    // T13 (F4): level frames reach the line's levels without touching any observed state.
    @Test func levelFramesChangeNoObservedState() async {
        let client = MockClient()
        let (voice, _) = await recording(client)
        guard let id = client.state.dictationId else { return #expect(Bool(false), "a dictation runs") }
        nonisolated(unsafe) var changed = false
        withObservationTracking {
            _ = (voice.isActive, voice.surface, voice.phase, voice.committed, voice.tentative, voice.liveLost)
            _ = (voice.startedAt, voice.ending, voice.delivered, voice.micSwitch == nil, voice.failure)
        } onChange: {
            changed = true
        }
        for i in 0..<60 {
            client.sendLevels(DictationLevels(id: id, low: Float(-60 + i), middle: -30, high: -40))
            await Task.yield()
        }
        await until { voice.levels.bands.first == -1 }
        #expect(voice.levels.bands == [-1, -30, -40])
        #expect(!changed)
    }

    // T14 (F5): after the event stream lags, a dictation the backend no longer runs ends the pill as failed; the same
    // one still running carries on.
    @Test func aLaggedStreamEndsAGoneDictationAndKeepsARunningOne() async {
        let client = MockClient()
        let (voice, _) = await recording(client)
        client.send(.lagged(missed: 3))
        await until { false }
        #expect(voice.ending == nil)
        #expect(voice.phase == .recording)
        client.update { $0.dictationId = nil }
        client.send(.lagged(missed: 3))
        await until { voice.ending != nil }
        #expect(voice.ending == .failed)
        #expect(voice.phase == .failed)
    }

    // T15 (F7): a failed ending says why, in the pill and in its label (the HUD's).
    @Test func aFailedEndingShowsItsReason() async {
        let client = MockClient()
        client.update { $0.dictationFails = .micUnavailable }
        let (voice, _) = await recording(client)
        voice.stop(.box)
        await until { voice.ending != nil }
        #expect(voice.ending == .failed)
        #expect(voice.failureReason == .micUnavailable)
        #expect(VoiceCopy.words(failure: voice.failureReason).failed == VoiceCopy.failed(.micUnavailable))
        #expect(voice.label == VoiceCopy.failed(.micUnavailable))
        #expect(VoiceCopy.failed(.micUnavailable) != VoiceCopy.failed(.transcriptionFailed))
    }

    // T16 (F8): dictation and recording refused for a permission reach the one handler. Never asked: macOS's prompt,
    // then exactly one retry (still missing, the offer, no second prompt). Refused: no prompt, the System Settings
    // offer, which opens the microphone pane.
    @Test func aMissingPermissionPromptsOnceThenOffersSystemSettings() async {
        let client = MockClient()
        let system = PreviewSystemServices()
        let shell = ShellViewModel(client: client, appName: "App", system: system)
        let chat = ChatViewModel(client: client)
        func calls(_ name: String) -> Int { client.state.calls.filter { $0 == name }.count }

        client.update { $0.permissions[.microphone] = .needsRequest }
        for (start, name) in [
            ({ await shell.voice.start(into: chat) }, "startDictation"),
            ({ await shell.toggleRecording() }, "startRecording"),
        ] as [(() async -> Void, String)] {
            system.permissions[.microphone] = .askable
            await start()
            #expect(system.permissions[.microphone] == .allowed, "macOS's prompt was shown for \(name)")
            #expect(calls(name) == 2, "exactly one retry of \(name)")
            #expect(shell.voice.permissionOffer == .microphone)
            shell.voice.dismissPermissionOffer()
        }

        client.update { $0.permissions[.microphone] = .needsSettings }
        system.permissions[.microphone] = .askable
        await shell.voice.start(into: chat)
        await shell.toggleRecording()
        #expect(system.permissions[.microphone] == .askable, "no prompt once refused")
        #expect(calls("startDictation") == 3 && calls("startRecording") == 3)
        #expect(shell.voice.permissionOffer == .microphone)
        shell.voice.openPermissionSettings()
        #expect(system.opened == [.microphone])
        #expect(shell.voice.permissionOffer == nil)
    }
}
