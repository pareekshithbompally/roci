import Client
import Foundation
import Testing
import UI

@testable import Features

/// Dictations on MockClient.
@MainActor @Suite struct DictationsViewModelTests {
    private func until(_ condition: () -> Bool) async {
        for _ in 0..<1_000 where !condition() { await Task.yield() }
    }

    private func dictation(_ id: String, _ date: Date) -> Dictation {
        Dictation(id: id, text: "Words \(id)", createdAt: date)
    }

    // T1: a date falls in the wrong group at an edge: a day, a week, a month or a year back.
    @Test func datesGroupByHowLongAgo() throws {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "UTC") ?? .current
        let now = Date(timeIntervalSince1970: 1_796_698_800)  // 8 Dec 2026, 03:00 UTC
        let items = try [31, 8, 1, 0, 7, 30, 400, 2].map { days in
            dictation("\(days)", try #require(calendar.date(byAdding: .day, value: -days, to: now)))
        }
        let groups = DayGroup.group(items, by: \.createdAt, now: now, calendar: calendar)
        #expect(groups.map { $0.items.map(\.id) } == [["0"], ["1"], ["2", "7"], ["8", "30"], ["31"], ["400"]])
        #expect(groups.prefix(4).map(\.title) == ["Today", "Yesterday", "Previous 7 Days", "Previous 30 Days"])
        #expect(groups[5].title.contains("2025"))
    }

    // T2: a delete that fails puts the dictation back and says so.
    @Test func aFailedDeleteComesBack() async {
        let client = MockClient()
        let kept = dictation("x", Date())
        client.update { $0.dictations[kept.id] = kept }
        let model = DictationsViewModel(client: client)
        await model.load()
        client.update { $0.failures["deleteDictation"] = ClientError(code: .database, detail: "x") }
        await model.delete(model.entries[0])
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

    // A search's hit from further down than the list has read copies and opens as its excerpt alone.
    @Test func aHitIsReadWhole() async {
        let client = MockClient()
        let words = "Order the spare meters before the warehouse closes"
        let old = Date(timeIntervalSinceNow: -86_400)
        client.update {
            for index in 0..<Paging.pageSize {
                $0.dictations["n\(index)"] = Dictation(id: "n\(index)", text: "Newer", createdAt: Date())
            }
            $0.dictations["old"] = Dictation(id: "old", text: words, createdAt: old)
        }
        let model = DictationsViewModel(client: client)
        await model.load()
        let hit = TextHit(kind: .dictation, id: "old", title: "", excerpt: "spare meters", at: old)
        #expect(await model.readWhole(.init(hit: hit, dictation: nil)) == words)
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
        await model.typing.task?.value
        #expect(client.state.calls.contains("search"))
        #expect(model.entries.map(\.id) == ["new", "old"])
        #expect(model.entries.allSatisfy { !$0.ranges.isEmpty })
    }

    // T5 (V2): scrolling to the end loads the next page once, with no repeats.
    @Test func scrollingLoadsTheNextPageOnce() async {
        let client = MockClient()
        let now = Date()
        let count = Paging.pageSize + 1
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

    // T7: a dictation saved while a second page shows pushes no row out of the list.
    @Test func aNewDictationLosesNoRow() async {
        let client = MockClient()
        let now = Date()
        let old = (0...Paging.pageSize).map { dictation("d\($0)", now.addingTimeInterval(-Double($0))) }
        client.update { state in for item in old { state.dictations[item.id] = item } }
        let model = DictationsViewModel(client: client)
        await model.load()
        await model.loadMore()
        client.update { $0.dictations["new"] = dictation("new", now.addingTimeInterval(1)) }
        await model.reload()
        #expect(model.entries.map(\.id) == ["new"] + old.map(\.id))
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
        await model.typing.task?.value
        #expect(model.phase == .noMatch)
        client.update { $0.failures["search"] = ClientError(code: .database, detail: "x") }
        await model.reload()
        #expect(model.phase == .failed(DictationsCopy.loadFailed))
    }
}
