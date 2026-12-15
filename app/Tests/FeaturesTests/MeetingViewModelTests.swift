import Client
import Foundation
import Testing

@testable import Features

/// The meeting page on MockClient.
@MainActor @Suite struct MeetingViewModelTests {
    private func until(_ condition: () -> Bool) async {
        for _ in 0..<1_000 where !condition() { await Task.yield() }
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

    // T3: New To-do files the form's draft under the meeting; a row's Edit opens the form on that to-do (the side pane
    // that shows it holds one thing at a time by construction, `SidePane`).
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
}
