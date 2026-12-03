import Foundation
import Testing

@testable import Client

@Suite struct MockClientTests {
    @Test func streamsAReplyAndSavesTheChat() async throws {
        let client = MockClient()
        let reply = try await client.streamChat(
            ChatInput(text: "hello", mentionedMeetingIds: [], reasoningEffort: .none))
        var text = ""
        var finished = false
        for try await event in reply.events {
            switch event {
            case .textDelta(let piece): text += piece
            case .finished: finished = true
            default: break
            }
        }
        #expect(text == "You said: hello")
        #expect(finished)
        let chat = try await client.getChat(id: reply.sessionId)
        #expect(chat.messages.map(\.role) == ["user", "assistant"])
    }

    @Test func queuedFailureThrowsOnce() async throws {
        let client = MockClient()
        client.update { $0.failures["countItems"] = ClientError(code: .database, detail: "x") }
        await #expect(throws: ClientError.self) { try await client.countItems() }
        _ = try await client.countItems()
        #expect(client.state.calls == ["countItems", "countItems"])
    }

    @Test func listsNewestFirstAndPages() async throws {
        let client = MockClient.demo(now: Date(unixMs: 10_000_000))
        let first = try await client.listItems(before: nil, limit: 2, filter: ItemFilter())
        #expect(first.map(\.id) == ["meeting:meeting-standup", "chat:chat-launch"])
        let rest = try await client.listItems(before: first.last?.cursor, limit: 10, filter: ItemFilter())
        #expect(rest.map(\.id) == ["meeting:meeting-review"])
        let meetings = try await client.listItems(before: nil, limit: 10, filter: ItemFilter(kind: .meeting))
        #expect(meetings.count == 2)
    }

    @Test func recordingEmitsEvents() async throws {
        let client = MockClient()
        let events = client.events()
        let start = try await client.startRecording(RecordInput(source: .microphone, title: "Call"))
        guard case .started(let id) = start else {
            Issue.record("not started")
            return
        }
        await client.pauseRecording()
        #expect(try await client.getRecorderState().isPaused)
        #expect(try await client.stopRecording(saveForLater: false) == id)
        var seen: [AppEvent] = []
        for await event in events {
            seen.append(event)
            if seen.count == 4 { break }
        }
        #expect(
            seen == [
                .recordingStarted(meetingId: id), .recordingPauseChanged(meetingId: id, paused: true),
                .recordingStopped(meetingId: id), .meetingUpdated(meetingId: id),
            ])
    }

    @Test func missingPermissionRefusesToRecord() async throws {
        let client = MockClient()
        client.update { $0.permissions[.systemAudio] = .needsSettings }
        #expect(
            try await client.startRecording(RecordInput(source: .system, title: "x"))
                == .missingPermission(.systemAudio))
    }
}
