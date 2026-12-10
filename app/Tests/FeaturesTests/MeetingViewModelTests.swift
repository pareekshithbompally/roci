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
    @Test func aChangeElsewhereShowsOnTheOpenPage() async throws {
        let client = MockClient.demo()
        let model = MeetingViewModel(client: client, id: "meeting-standup")
        await model.load()
        try await client.renameMeeting(id: "meeting-standup", title: "Launch standup")
        await until { model.title == "Launch standup" }
        #expect(model.title == "Launch standup")
    }

    // T3: the ＋ menu opens one corner panel at a time; a to-do row's Edit opens the form in Ask's place.
    @Test func theAddMenuOpensOnePanelAtATime() async throws {
        let client = MockClient.demo()
        let model = MeetingViewModel(client: client, id: "meeting-standup")
        await model.load()
        model.panel = .ask
        #expect(model.panel == .ask && !model.todos.isFormOpen)
        model.panel = .newTodo
        #expect(model.panel == .newTodo && model.todos.draft.meetingId == "meeting-standup")
        // A row's Edit with Ask open puts Ask away; closing the form leaves nothing open.
        model.panel = .ask
        let item = try #require(model.todos.items.first)
        model.todos.startEdit(item)
        #expect(model.panel == .newTodo && !model.todos.draft.isNew)
        model.panel = nil
        #expect(model.panel == nil)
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
