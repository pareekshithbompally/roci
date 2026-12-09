import Client
import Foundation
import Testing

@testable import Features

/// To-dos on MockClient.
@MainActor @Suite struct TodosViewModelTests {
    private func until(_ condition: () -> Bool) async {
        for _ in 0..<1_000 where !condition() { await Task.yield() }
    }

    private func todo(_ id: String) -> TodoItem {
        TodoItem(id: id, text: "Do \(id)", completed: false, source: "user", createdAt: Date())
    }

    // T1: a tick shows at once; when it fails the to-do comes back open and the screen says so.
    @Test func aFailedTickComesBack() async {
        let client = MockClient()
        client.update { $0.todos["a"] = todo("a") }
        let model = TodosViewModel(client: client)
        await model.load()
        client.update { $0.failures["setTodoCompleted"] = ClientError(code: .database, detail: "x") }
        await model.setDone(model.items[0], true)
        #expect(model.items.map(\.completed) == [false])
        #expect(model.failure != nil)
    }

    // T2: the ＋ form saves a typed due (day and time) and closes; a blank title can't be saved.
    @Test func theFormSavesATypedDueAndCloses() async throws {
        let client = MockClient()
        let model = TodosViewModel(client: client)
        await model.load()
        model.isFormOpen = true
        #expect(model.draft?.canSave == false)
        let day = try #require(Calendar.current.date(from: DateComponents(year: 2030, month: 1, day: 2, hour: 16)))
        model.draft?.text = "  Book the demo  "
        model.draft?.hasDate = true
        model.draft?.hasTime = true
        model.draft?.date = day
        await model.saveDraft()
        #expect(model.draft == nil)
        let saved = try #require(client.state.todos.values.first)
        #expect(saved.text == "Book the demo")
        #expect(saved.due == TodoDue(year: 2030, month: 1, day: 2, time: .init(hour: 16, minute: 0)))
    }

    // T3: a to-do added elsewhere (chat, a summary, Reminders) shows without the user reloading.
    @Test func aToDoAddedElsewhereShows() async throws {
        let client = MockClient()
        let model = TodosViewModel(client: client)
        await model.load()
        try await client.saveTodo(TodoInput(id: "chat", text: "From chat"))
        await until { !model.items.isEmpty }
        #expect(model.items.map(\.id) == ["chat"])
        #expect(model.openCount == 1)
    }
}
