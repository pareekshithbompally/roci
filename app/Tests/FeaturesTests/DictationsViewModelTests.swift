import Client
import Foundation
import Testing

@testable import Features

/// Dictations on MockClient.
@MainActor @Suite struct DictationsViewModelTests {
    private func until(_ condition: () -> Bool) async {
        for _ in 0..<1_000 where !condition() { await Task.yield() }
    }

    private func dictation(_ id: String, _ date: Date) -> Dictation {
        Dictation(id: id, text: "Words \(id)", createdAt: date)
    }

    // T1: dictations sit under Today, Yesterday, then their dates, newest first.
    @Test func dictationsGroupByDayNewestFirst() {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "UTC") ?? .current
        let now = Date(timeIntervalSince1970: 1_796_688_000)  // 8 Dec 2026, 00:00 UTC
        let hour: TimeInterval = 3_600
        let items = [
            dictation("a", now.addingTimeInterval(-30 * hour)),
            dictation("b", now.addingTimeInterval(hour)),
            dictation("c", now.addingTimeInterval(-hour)),
            dictation("d", now.addingTimeInterval(2 * hour)),
        ]
        let days = DictationsViewModel.days(items, now: now.addingTimeInterval(3 * hour), calendar: calendar)
        #expect(days.map(\.title).prefix(2) == ["Today", "Yesterday"])
        #expect(days.count == 3)
        #expect(days[0].items.map(\.id) == ["d", "b"])
        #expect(days[1].items.map(\.id) == ["c"])
        #expect(days[2].items.map(\.id) == ["a"])
    }

    // T2: a delete that fails puts the dictation back and says so.
    @Test func aFailedDeleteComesBack() async {
        let client = MockClient()
        let kept = dictation("x", Date())
        client.update { $0.dictations[kept.id] = kept }
        let model = DictationsViewModel(client: client)
        await model.load()
        client.update { $0.failures["deleteDictation"] = ClientError(code: .database, detail: "x") }
        model.deleting = kept
        await model.confirmDelete()
        #expect(model.all.map(\.id) == ["x"])
        #expect(model.failure != nil)
    }

    // T3: a notice about a dictation that couldn't be pasted opens Dictations with that one open.
    @Test func theNoticeLinkOpensItsDictation() async {
        let client = MockClient()
        let shell = ShellViewModel(client: client, appName: "App")
        await shell.start()
        client.send(.notificationAnswered(noticeId: "n", action: "open", userInfo: ["open": "dictation:d1"]))
        await until { shell.destination == .dictations }
        #expect(shell.destination == .dictations)
        #expect(shell.dictations.openId == "d1")
        #expect(shell.dictations.selectedId == "d1")
    }
}
