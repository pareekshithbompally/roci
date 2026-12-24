import Client
import Foundation
import Testing

@testable import Features

/// The meeting page on MockClient.
@MainActor @Suite struct MeetingViewModelTests {
    private func until(_ condition: () -> Bool) async {
        for _ in 0..<1_000 where !condition() { try? await Task.sleep(for: .milliseconds(1)) }
    }

    // T1: the notice offers Run on Rust's next step, Cancel while one runs, Set up AI when Rust says so, else nothing.
    @Test func theNoticeFollowsRustsNextStep() async {
        let client = MockClient.demo()
        let model = MeetingViewModel(client: client, id: "meeting-review")
        let cases: [(MeetingPhase, MeetingStep?, MeetingViewModel.NoticeAction?)] = [
            (.captured, .transcribe, .run), (.transcribed, .summarize, .run), (.transcribing, .transcribe, .cancel),
            (.ready, nil, nil), (.failed(step: .summarize, error: "No model", needsSetup: true), .summarize, .setUpAI),
            (.failed(step: .transcribe, error: "Offline", needsSetup: false), .transcribe, .run),
            (.failed(step: .record, error: "No audio", needsSetup: false), nil, nil),
        ]
        for (phase, step, action) in cases {
            client.update {
                $0.meetings["meeting-review"]?.phase = phase
                $0.meetings["meeting-review"]?.nextStep = step
            }
            await model.reload()
            #expect(model.noticeAction == action, "\(phase)")
        }
    }

    // T2: a meeting changed elsewhere (a summary landing, a rename) shows on its open page without a reload.
    /// Read ahead but not opened, then changed: it opens as it is now.
    @Test func aMeetingReadAheadOpensAsItIsNow() async throws {
        let client = MockClient.demo()
        let model = MeetingViewModel(client: client, id: "meeting-standup")
        await model.prepare()
        client.update { $0.meetings["meeting-standup"]?.title = "Renamed" }
        await model.load()
        #expect(model.title == "Renamed")
        model.stop()
    }

    @Test func aChangeElsewhereShowsOnTheOpenPage() async throws {
        let client = MockClient.demo()
        let model = MeetingViewModel(client: client, id: "meeting-standup")
        await model.load()
        try await client.renameMeeting(id: "meeting-standup", title: "Launch standup")
        await until { model.title == "Launch standup" }
        #expect(model.title == "Launch standup")
    }

    // T3: New To-do files the form's draft under the meeting; a row's Edit opens the form on that to-do.
    @Test func theToDoFormOpensOnTheMeetingOrARow() async throws {
        let client = MockClient.demo()
        let model = MeetingViewModel(client: client, id: "meeting-standup")
        await model.load()
        model.todos.isFormOpen = true
        #expect(model.todos.isFormOpen && model.todos.draft.meetingId == "meeting-standup")
        model.todos.isFormOpen = false
        let item = try #require(model.todos.items.first)
        model.todos.startEdit(item)
        #expect(model.todos.isFormOpen && !model.todos.draft.isNew)
    }

    // T4: a recording meeting shows only its live transcript and notes, with the recorder; Stop hands it to the pipeline.
    @Test func aRecordingOpensLiveAndStopHandsItOn() async throws {
        let client = MockClient.demo()
        guard case .started(let id) = try await client.startRecording(RecordInput(title: "Standup")) else {
            Issue.record("the recording didn't start")
            return
        }
        let model = MeetingViewModel(client: client, id: id)
        await model.load()
        #expect(model.recording != nil && model.tab == .meeting && model.tabs == [.meeting, .notes])
        await model.stopRecording(saveForLater: true)
        await until { model.recording == nil && model.detail?.phase == .captured }
        #expect(model.recording == nil)
        #expect(model.detail?.phase == .captured)
    }

    // T5: a redo sends what the sheet shows; one that fails keeps the choices, and one that is done lets them go.
    @Test func aRedoSendsItsChoicesAndKeepsThemUntilDone() async throws {
        let client = MockClient.demo()
        client.update { $0.redoOutcome = .failed("Offline") }
        let model = MeetingViewModel(client: client, id: "meeting-standup")
        await model.prepare()
        await model.openRedo()
        let redo = try #require(model.redo)
        let cloud = ModelRef(provider: "openai", model: "gpt-transcribe")
        redo.speech = cloud
        redo.toggleLanguage("hi")
        redo.toggleLanguage("en")
        redo.removeName("Sam Rivera")
        redo.addName(" BrightCart ")
        redo.addName("priya shah")
        redo.note = "Shorter"
        await model.runRedo()
        let sent = try #require(client.state.redone.last)
        #expect(sent.step == .transcribe)
        #expect(
            sent.choices
                == RunChoices(model: cloud, languages: ["en"], note: "Shorter"))
        #expect(sent.names == ["Priya Shah", "BrightCart"])
        #expect(!model.isRedoOpen && model.failure == "Offline" && model.redo === redo)

        // Its summary, retried, keeps the note and takes the names as corrected since, on the summary's own model.
        client.update {
            $0.meetings["meeting-standup"]?.nextStep = .summarize
            $0.meetings["meeting-standup"]?.names = ["Priya Shah", "BrightCart AI"]
            $0.redoOutcome = .done
        }
        await model.reload()
        await model.run()
        let retried = try #require(client.state.redone.last)
        #expect(retried.step == .summarize)
        #expect(retried.names == ["Priya Shah", "BrightCart AI"] && retried.choices == RunChoices(note: "Shorter"))
        #expect(model.redo == nil)
    }

    // T7: a correction the vocabulary refuses changes nothing; one it takes corrects the meeting.
    @Test func aRefusedSpellingLeavesTheMeetingAsItWas() async throws {
        let client = MockClient.demo()
        client.update { $0.personalizationProblem = .emptyTerm }
        let model = CorrectNameViewModel(client: client, id: "meeting-standup", heard: "beta")
        model.name.query = "Beta One"
        model.remembers = true
        await model.readCount()
        #expect(model.canCorrect && model.count == 1)
        model.heard = "bet"
        #expect(!model.canCorrect, "a count for another spelling doesn't stand")
        model.heard = "beta"
        #expect(await !model.correct())
        #expect(
            model.failure != nil
                && client.state.meetings["meeting-standup"]?.turns[1].text.contains("Beta One") == false)
        client.update { $0.personalizationProblem = nil }
        #expect(await model.correct())
        #expect(client.state.meetings["meeting-standup"]?.turns[1].text.contains("Beta One") == true)
    }

    // Words taken from the text find the name everywhere: "Brightcard’s" is Brightcard, and a full stop isn't part of it.
    @Test(arguments: [("Brightcard’s", "Brightcard"), (" Priya Shah, ", "Priya Shah"), ("O'Neil", "O'Neil")])
    func aNameIsReadOutOfTheWordsPicked(words: String, name: String) {
        #expect(CorrectNameViewModel(client: MockClient.demo(), id: "meeting-standup", picked: words).heard == name)
    }

    // A right name that ends in the ’s or full stop picked with the wrong one doesn't get a second.
    @Test(arguments: [
        ("Macdonald’s", "McDonald's", "McDonald's"), ("Macdonald’s.", "McDonald’s", "McDonald’s."),
        ("Akme Inc.", "Acme Inc.", "Acme Inc."), ("Brightcard’s", "BrightCart", "BrightCart’s"),
    ])
    func aNamesOwnEndingIsNotDoubled(picked: String, right: String, reads: String) async {
        let client = MockClient.demo()
        client.update { $0.meetings["meeting-standup"]?.turns[0].text = picked }
        let model = CorrectNameViewModel(client: client, id: "meeting-standup", picked: picked)
        model.name.query = right
        await model.readCount()
        #expect(model.canCorrect)
        #expect(await model.correct())
        #expect(client.state.meetings["meeting-standup"]?.turns[0].text == reads)
    }

    // Corrected far down a long transcript, every page read on stays, with its words right.
    @Test func aCorrectionKeepsThePagesReadOn() async throws {
        let client = MockClient.demo()
        client.update {
            $0.meetings["meeting-standup"]?.turns = (0..<250).map {
                Turn(speaker: "You", startMs: $0, text: "Akme \($0)")
            }
        }
        let model = MeetingViewModel(client: client, id: "meeting-standup")
        await model.reload()
        await model.loadTurns(through: 249)
        #expect(model.turns.count == 250)
        _ = try await client.correctName(meetingId: "meeting-standup", heard: "Akme", name: "Acme", remember: false)
        await model.finishCorrecting()
        #expect(model.turns.count == 250 && model.turns[249].text == "Acme 249")
    }

    // ⌘F's words are the person's own: nothing is taken off them.
    @Test func wordsBeingFoundAreCorrectedAsTyped() {
        let model = MeetingViewModel(client: MockClient.demo(), id: "meeting-standup")
        model.findQuery = "C#"
        model.openCorrectName()
        #expect(model.correcting?.heard == "C#")
    }

    // T6: with the recording gone, only the summary can be done again.
    @Test func withoutItsRecordingOnlyTheSummaryIsRedone() async throws {
        let client = MockClient.demo()
        client.update { $0.meetings["meeting-standup"]?.canRetranscribe = false }
        let model = MeetingViewModel(client: client, id: "meeting-standup")
        await model.prepare()
        await model.openRedo()
        #expect(model.redo?.step == .summarize)
    }
}
