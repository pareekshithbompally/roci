import Client
import Foundation
import Testing
import UI

@testable import Features

@MainActor @Suite struct NotificationsSettingsTests {
    @Test func aSwitchSavesItsKindAndKeepsTheRest() async throws {
        var state = MockState()
        state.settings["notifications"] = #"{"chatReplies": false, "meetingLeadMinutes": 5}"#
        let client = MockClient(state: state)
        let model = NotificationsSettingsViewModel(client: client, system: PreviewSystemServices())
        await model.load()
        #expect(model.prefs.value.chatReplies == false)
        #expect(model.prefs.value.meetingLeadMinutes == 5)
        #expect(model.prefs.value.recordingReady)

        await model.prefs.set(\.recordingReady, false)
        let saved = try #require(client.state.settings["notifications"])
        let prefs = try JSONDecoder().decode(NotificationPrefs.self, from: Data(saved.utf8))
        #expect(prefs.recordingReady == false && prefs.chatReplies == false && prefs.meetingLeadMinutes == 5)
    }

    @Test func permissionIsAskedThenAllowed() async {
        var state = MockState()
        state.notificationStatus = .notDetermined
        let client = MockClient(state: state)
        let model = NotificationsSettingsViewModel(client: client, system: PreviewSystemServices())
        await model.load()
        #expect(model.access == .askable)
        await model.requestAccess()
        #expect(model.access == .allowed)
    }

    @Test func deniedOpensSystemSettingsAndBlocksTheSwitches() async {
        var state = MockState()
        state.notificationStatus = .denied
        let client = MockClient(state: state)
        let system = PreviewSystemServices()
        let model = NotificationsSettingsViewModel(client: client, system: system)
        await model.load()
        #expect(model.isBlocked)
        model.openSystemSettings()
        #expect(system.opened == [.notifications])
    }
}

@MainActor @Suite struct MeetingReminderRecordingTests {
    @Test func recordingAReminderKeepsTheEventAndJoinOpensItsLink() async throws {
        let client = MockClient()
        let system = PreviewSystemServices()
        let shell = ShellViewModel(client: client, appName: "App", system: system)
        let event = CalendarEvent(
            eventId: "event-1", title: "Weekly sync", startDate: "2026-12-05T10:00:00Z",
            endDate: "2026-12-05T10:30:00Z", startMs: 0, endMs: 0,
            attendees: [Attendee(name: "Ana Ruiz", status: "accepted", isOrganizer: false)], calendarName: "Work",
            isAllDay: false, isCancelled: false, isFree: false, meetingUrl: "https://zoom.us/j/1")
        await shell.record(event, join: true)
        #expect(system.openedLinks == [URL(string: "https://zoom.us/j/1")])
        guard case .meeting(let id) = shell.destination else {
            Issue.record("the recording's meeting isn't open")
            return
        }
        let meeting = try #require(client.state.meetings[id])
        #expect(meeting.title == "Weekly sync")
        #expect(meeting.calendarEventId == "event-1")
        #expect(CalendarMeta.parse(meeting.calendarMeta)?.participants.first?.name == "Ana Ruiz")
    }
}
