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
        let days = DayGroup.group(items, by: \.createdAt, now: now.addingTimeInterval(3 * hour), calendar: calendar)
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
        model.deleting = model.entries.first
        await model.confirmDelete()
        #expect(model.entries.map(\.id) == ["x"])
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
        #expect(shell.dictations.selection.detailsId == "d1")
        #expect(shell.dictations.selection.selectedId == "d1")
    }

    // T4 (V1): the search asks the backend for dictations and shows its hits newest first, matched words marked.
    @Test func theSearchShowsTheBackendsHitsInOrder() async {
        let client = MockClient()
        let now = Date()
        client.update {
            $0.dictations["old"] = Dictation(
                id: "old", text: "Ship the meter on Friday", createdAt: now.addingTimeInterval(-60))
            $0.dictations["new"] = Dictation(id: "new", text: "Meter readings are late", createdAt: now)
            $0.dictations["other"] = Dictation(id: "other", text: "Lunch at noon", createdAt: now)
        }
        let model = DictationsViewModel(client: client)
        await model.load()
        model.query = "meter"
        await model.pending?.value
        #expect(client.state.calls.contains("search"))
        #expect(model.entries.map(\.id) == ["new", "old"])
        #expect(model.entries.allSatisfy { !$0.ranges.isEmpty })
    }

    // T5 (V2): scrolling to the end loads the next page once, with no repeats.
    @Test func scrollingLoadsTheNextPageOnce() async {
        let client = MockClient()
        let now = Date()
        let count = DictationsViewModel.pageSize + 1
        client.update { state in
            for index in 0..<count {
                let item = dictation("d\(index)", now.addingTimeInterval(-Double(index)))
                state.dictations[item.id] = item
            }
        }
        let model = DictationsViewModel(client: client)
        await model.load()
        #expect(model.hasMore)
        async let first: Void = model.loadMore()
        async let second: Void = model.loadMore()
        _ = await (first, second)
        await model.loadMore()
        #expect(client.state.calls.filter { $0 == "listDictations" }.count == 2)
        #expect(Set(model.entries.map(\.id)).count == count)
        #expect(!model.hasMore)
    }

    // T6 (V3): the list reaches each phase: first load, empty, no match, failed.
    @Test func theListReachesEachPhase() async {
        let client = MockClient()
        let model = DictationsViewModel(client: client)
        #expect(model.phase == .firstLoad)
        await model.load()
        #expect(model.phase == .empty)
        client.update { $0.dictations["a"] = dictation("a", Date()) }
        await model.reload()
        #expect(model.phase == .loaded)
        model.query = "zzz"
        await model.pending?.value
        #expect(model.phase == .noMatch)
        client.update { $0.failures["search"] = ClientError(code: .database, detail: "x") }
        await model.reload()
        #expect(model.phase == .failed(DictationsCopy.loadFailed))
    }
}
