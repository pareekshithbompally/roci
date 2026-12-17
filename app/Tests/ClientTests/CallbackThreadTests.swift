import Foundation
import Testing

@testable import Client

/// Callbacks block the backend's thread on async platform work, so one on the main thread would deadlock the app
/// (`CallbackThread`). These prove the guard and that `LocalClient` never lets the backend call back on main.
@Suite struct CallbackThreadTests {
    @Test func mainThreadIsAProblem() {
        #expect(CallbackThread.problem(isMainThread: true) != nil)
        #expect(CallbackThread.problem(isMainThread: false) == nil)
    }

    @Test func callbackOnMainStopsADebugBuild() async {
        await #expect(processExitsWith: .failure) {
            await MainActor.run { _ = CallbackThread.assertOffMain() }
        }
    }

    @Test func blockingCallRunsOffMain() throws {
        let value = try BlockingCall.run { 42 }
        #expect(value == 42)
    }

    /// Starts the real backend with platform services that record their thread and hop to the main actor while the
    /// backend waits, then calls into the backend from the main actor: no callback may run on main, and none may hang.
    @MainActor @Test(.timeLimit(.minutes(1))) func backendCallsBackOffMain() async throws {
        let calendar = RecordingCalendar()
        let notices = RecordingNotices()
        let data = FileManager.default.temporaryDirectory.appending(path: "client-tests-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: data) }
        let client = try await LocalClient.start(
            config: BackendSetup.forTests(data: data),
            platform: PlatformServices(calendar: calendar, notices: notices))

        // Upcoming reads the calendar only while its integration is on.
        try await client.updateIntegration(.calendar, .setEnabled(true))
        _ = try await client.listUpcoming(start: .now, end: .now.addingTimeInterval(3600))
        _ = await client.getNotificationStatus()
        _ = try await client.requestNotificationPermission()
        await client.shutdown()

        #expect(calendar.calls.value > 0)
        #expect(notices.calls.value > 0)
        #expect(calendar.mainThreadCalls.value == 0)
        #expect(notices.mainThreadCalls.value == 0)
    }
}

/// A thread-safe counter for the fakes.
final class Counter: @unchecked Sendable {
    private let lock = NSLock()
    private var count = 0

    var value: Int { lock.withLock { count } }

    func add() { lock.withLock { count += 1 } }
}

final class RecordingCalendar: CalendarStore {
    let calls = Counter()
    let mainThreadCalls = Counter()

    func requestAccess() async -> Bool { true }
    func save(_ draft: EventDraft) throws {}
    func events(start: Date, end: Date) throws -> [CalendarEvent] {
        calls.add()
        if Thread.isMainThread { mainThreadCalls.add() }
        return []
    }
}

final class RecordingNotices: NoticeCenter {
    let calls = Counter()
    let mainThreadCalls = Counter()

    /// Records the caller's thread, then does what a real implementation may: awaits the main actor.
    private func record() async {
        calls.add()
        if pthread_main_np() != 0 { mainThreadCalls.add() }
        await MainActor.run {}
    }

    func status() async throws -> NotificationStatus {
        await record()
        return .authorized
    }

    func requestPermission() async throws -> (status: NotificationStatus, error: String?) {
        await record()
        return (.authorized, nil)
    }

    func setCategories(_ categories: [NoticeCategory]) async throws { await record() }
    func show(_ notice: Notice, at: Date?) async throws { await record() }
    func remove(ids: [String]) async throws { await record() }
    func removePending(prefix: String) async throws { await record() }
}

extension BackendSetup {
    /// A backend on its own data folder and Keychain item, so tests never touch the user's.
    static func forTests(data: URL) -> BackendSetup {
        let identity = AppIdentity(
            bundleId: "test.backend", displayName: "BackendTests", urlScheme: "test", version: "0")
        var setup = BackendSetup(identity: identity, resources: resourcesPath, llamaServer: nil, mcpCommand: nil)
        setup.appData = data.path
        setup.database = data.appending(path: "tests.db").path
        setup.logs = data.appending(path: "logs").path
        setup.downloads = data.appending(path: "downloads").path
        return setup
    }

    /// crates/core/resources, from this file's place in the repo.
    static var resourcesPath: String {
        URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().appending(path: "crates/core/resources").path
    }
}
