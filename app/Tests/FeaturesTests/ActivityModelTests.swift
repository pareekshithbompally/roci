import Client
import Foundation
import Testing

@testable import Features

@MainActor @Suite struct ActivityModelTests {
    private static let download = ActivityItem(
        id: "model:w", subjectId: "w", kind: .download, status: .failed, stage: .downloading, title: "Whisper",
        failure: "Disk full", actions: [.retry])

    private func until(_ condition: () -> Bool) async {
        for _ in 0..<1_000 where !condition() { await Task.yield() }
    }

    // A1: the sidebar's list follows the backend's word that it changed, and is empty (no button) when nothing runs.
    @Test func theListFollowsActivityChanged() async {
        let client = MockClient()
        let shell = ShellViewModel(client: client, appName: "App")
        await shell.start()
        #expect(shell.activity.items.isEmpty)
        client.update { $0.activity = [Self.download] }
        client.send(.activityChanged)
        await until { !shell.activity.items.isEmpty }
        #expect(shell.activity.items.map(\.id) == ["model:w"])
        #expect(shell.activity.summary.failed && shell.activity.canClear)
        shell.stop()
    }

    // A2: a row's buttons reach what they act on: Retry starts the download again, Open shows the meeting.
    @Test func rowButtonsReachTheirTargets() async {
        let client = MockClient()
        let shell = ShellViewModel(client: client, appName: "App")
        await shell.run(.retry, on: Self.download)
        #expect(client.state.calls.contains("startModelDownload"))
        let meeting = ActivityItem(
            id: "meeting:m", subjectId: "m", kind: .processing, status: .active, stage: .summarizing, title: "Weekly",
            actions: [.open])
        await shell.run(.open, on: meeting)
        #expect(shell.destination == .meeting(id: "m"))
    }
}
