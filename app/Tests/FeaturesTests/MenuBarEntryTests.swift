import Client
import Foundation
import Testing
import UI

@testable import Features

@MainActor @Suite struct MenuBarEntryTests {
    // M1: Stop with its clock (paused said), an upcoming meeting's details, a task's percent, the speech model checked.
    @Test func itemsReadAsTheOldTray() {
        #expect(
            MenuBarEntry.stopRecording(paused: true).title(appName: "Roci", clock: "1:05")
                == "Stop Recording · 1:05 (paused)")
        // Fixed words on the menu's own rows, so its width never changes with a meeting or a model.
        #expect(MenuBarEntry.upcomingMeetings.title(appName: "Roci") == "Upcoming Meetings")
        #expect(MenuBarEntry.speechModel.title(appName: "Roci") == "Speech Model")
        let now = Date()
        let started = MenuBarEntry.upcomingMeeting(
            MenuBarMeeting(
                occurrence: "o", title: "Weekly", start: now, end: now.addingTimeInterval(1800), provider: "Zoom",
                attendees: 1))
        #expect(started.title(appName: "Roci") == "Weekly")
        #expect(started.details(now: now)?.hasSuffix(" · now · Zoom · 1 person") == true)
        let task = ActivityItem(
            id: "model:w", subjectId: "w", kind: .download, status: .active, stage: .downloading, title: "Whisper",
            percent: 42)
        #expect(MenuBarEntry.activity(task).title(appName: "Roci") == "Whisper · 42%")
        let chosen = MenuBarEntry.speechChoice(
            model: ModelRef(provider: "local", model: "p"), name: "Parakeet", selected: true)
        #expect(chosen.isChecked && chosen.isInert)
        #expect(MenuBarEntry.quit.title(appName: "Roci") == "Quit Roci")
    }

    /// The rows that copy when picked say so with the copy mark; a row that opens the app has none.
    @Test func rowsThatCopyCarryTheCopyMark() {
        #expect(MenuBarEntry.recentMeeting(id: "m", title: "Weekly").systemImage == CopyButton.symbol)
        #expect(MenuBarEntry.recentDictation(id: "d", title: "Ship", text: "Ship it").systemImage == CopyButton.symbol)
        #expect(MenuBarEntry.recentMeetings.systemImage == nil)
    }
}
