import Client
import Foundation
import Testing

@testable import Features

@MainActor @Suite struct ShellViewModelTests {
    @Test func startLoadsHistoryNewestFirst() async {
        let model = ShellViewModel(client: MockClient.demo(now: Date(unixMs: 10_000_000)), appName: "App")
        await model.start()
        #expect(model.history.map(\.id) == ["meeting:meeting-standup", "chat:chat-launch", "meeting:meeting-review"])
        model.stop()
    }

    @Test func recordingOpensTheMeetingAndStops() async {
        let client = MockClient()
        let model = ShellViewModel(client: client, appName: "App")
        await model.toggleRecording()
        guard case .meeting(let id) = model.destination else {
            Issue.record("the new meeting isn't open")
            return
        }
        #expect(model.recorder.meetingId == id)
        await model.toggleRecording()
        #expect(model.recorder == .idle)
        #expect(client.state.calls.contains("stopRecording"))
    }

    @Test func refusedRecordingAsksForThePermission() async {
        let client = MockClient()
        client.update { $0.permissions[.microphone] = .needsRequest }
        let model = ShellViewModel(client: client, appName: "App")
        await model.toggleRecording()
        #expect(model.missingPermission == .microphone)
        #expect(model.destination == .newChat)
    }

    @Test func deletingTheOpenMeetingLeavesIt() async {
        let client = MockClient.demo()
        let model = ShellViewModel(client: client, appName: "App")
        await model.start()
        let standup = model.history.first { $0.id == "meeting:meeting-standup" }!
        model.open(.meeting(id: "meeting-standup"))
        await model.delete(standup)
        #expect(model.destination == .newChat)
        #expect(client.state.meetings["meeting-standup"] == nil)
        model.stop()
    }

    @Test func renameTrimsAndSaves() async {
        let client = MockClient.demo()
        let model = ShellViewModel(client: client, appName: "App")
        await model.start()
        let chat = model.history.first { $0.id == "chat:chat-launch" }!
        await model.rename(chat, to: "  Launch  ")
        #expect(client.state.chats["chat-launch"]?.title == "Launch")
        #expect(model.history.contains { $0.title == "Launch" })
        model.stop()
    }

    @Test func failedDeleteShowsANoticeAndRestores() async {
        let client = MockClient.demo()
        client.update { $0.failures["deleteChat"] = ClientError(code: .database, detail: "x") }
        let model = ShellViewModel(client: client, appName: "App")
        await model.start()
        let chat = model.history.first { $0.id == "chat:chat-launch" }!
        await model.delete(chat)
        #expect(model.notice?.code == .database)
        #expect(model.history.contains { $0.id == chat.id })
        model.stop()
    }

    /// The app's links (Rust parses them) do their job in the shell: recording links don't start a second recording or
    /// stop one that isn't running, Settings opens, a known meeting opens and an unknown one says so.
    @Test func linksRunTheirActions() async {
        let client = MockClient.demo()
        let model = ShellViewModel(client: client, appName: "App")
        await model.run(.stop)
        #expect(!client.state.calls.contains("stopRecording"))
        await model.run(.record)
        let recording = model.recorder.meetingId
        #expect(recording != nil)
        await model.run(.record)
        #expect(model.recorder.meetingId == recording)
        await model.run(.stop)
        #expect(model.recorder == .idle)

        await model.run(.settings)
        #expect(model.settings != nil)
        await model.run(.meeting(id: "meeting-standup"))
        #expect(model.settings == nil)
        #expect(model.destination == .meeting(id: "meeting-standup"))
        await model.run(.meeting(id: "gone"))
        #expect(model.linkFailure == "That meeting isn’t in App.")
        #expect(model.destination == .meeting(id: "meeting-standup"))
    }

    @Test func phasesFollowStoredStatuses() {
        #expect(MeetingPhase(MeetingStatus(status: "captured")) == .notTranscribed)
        #expect(MeetingPhase(MeetingStatus(status: "transcribed")) == .notSummarized)
        #expect(MeetingPhase(MeetingStatus(status: "failed", failedStep: "transcribe"))?.label == "Couldn't transcribe")
        #expect(MeetingPhase(MeetingStatus(status: "something new")) == nil)
    }
}
