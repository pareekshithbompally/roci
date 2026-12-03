import Bindings
import Foundation
import Testing

@testable import Client

@Suite struct MappingTests {
    @Test func unixMillisecondsBecomeDates() {
        let date = Date(unixMs: 1_700_000_000_123)
        #expect(date.unixMs == 1_700_000_000_123)
    }

    @Test func meetingRowMaps() {
        let row = MeetingRow(
            id: "m", title: "Standup", inputSource: nil,
            status: Bindings.MeetingStatus(status: "ready", failedStep: nil, error: nil), calendarEventId: nil,
            calendarMeta: nil, createdAt: 1_000, updatedAt: 2_000, categories: ["Team"], recordingFilename: "a.wav",
            audioRemovedAt: nil)
        let meeting = Meeting(row)
        #expect(meeting.createdAt == Date(unixMs: 1_000))
        #expect(meeting.status.status == "ready")
        #expect(meeting.recordingFilename == "a.wav")
    }

    @Test func emptySessionItemIsDropped() {
        #expect(SessionItem(Bindings.SessionItem(kind: .meeting, meeting: nil, chat: nil)) == nil)
        let chat = Bindings.SessionItem(
            kind: .chat, meeting: nil, chat: ChatIndexRow(id: "c", title: "T", lastMessageAt: 5, messageCount: 2))
        #expect(SessionItem(chat)?.id == "chat:c")
    }

    @Test func inputsRoundTrip() {
        let input = Client.ChatInput(
            sessionId: "s", text: "hi", mentionedMeetingIds: ["m"], reasoningEffort: .high, modelFile: nil)
        #expect(input.bindings.reasoningEffort == .high)
        #expect(input.bindings.mentionedMeetingIds == ["m"])
        let filter = Client.ItemFilter(kind: Client.ItemKind.meeting, since: Date(unixMs: 10), words: ["a"])
        #expect(filter.bindings.since == 10)
        #expect(filter.bindings.kind == .meeting)
    }

    @Test func eventsMap() {
        #expect(AppEvent(ApiEvent.lagged(missed: 3)) == .lagged(missed: 3))
        #expect(AppEvent(ApiEvent.core(event: .meetingUpdated(meetingId: "m"))) == .meetingUpdated(meetingId: "m"))
        #expect(
            AppEvent(ApiEvent.core(event: .indexProgressed(done: 1, total: 4))) == .indexProgressed(done: 1, total: 4))
    }

    @Test func recorderStateMaps() {
        let state = Client.RecorderState(
            Bindings.RecorderState.recording(meetingId: "m", recordedMs: 1_500, paused: true, liveStreaming: false))
        #expect(state.meetingId == "m")
        #expect(state.isPaused)
        #expect(state == .recording(meetingId: "m", recorded: .milliseconds(1_500), paused: true, liveStreaming: false))
    }
}
