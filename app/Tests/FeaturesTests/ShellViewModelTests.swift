import Client
import Foundation
import Testing
import UI

@testable import Features

@MainActor @Suite struct ShellViewModelTests {
    @Test func startLoadsHistoryNewestFirst() async {
        let model = ShellViewModel(client: MockClient.demo(now: Date(unixMs: 10_000_000)), appName: "App")
        await model.start()
        #expect(
            model.history.map(\.id) == [
                "meeting:meeting-standup", "chat:chat-launch", "meeting:meeting-review", "chat:chat-formulas",
            ])
        model.stop()
    }

    @Test func recordingOpensTheMeetingAndStops() async {
        let client = MockClient()
        let model = ShellViewModel(client: client, appName: "App")
        await model.toggleRecording()
        guard case .meeting(let id) = model.destination else {
            Issue.record("the new meeting isn't open")
            return
        }
        #expect(model.recorder.meetingId == id)
        await model.toggleRecording()
        #expect(model.recorder == .idle)
        #expect(client.state.calls.contains("stopRecording"))
    }

    @Test func deletingTheOpenMeetingLeavesIt() async {
        let client = MockClient.demo()
        let model = ShellViewModel(client: client, appName: "App")
        await model.start()
        let standup = model.history.first { $0.id == "meeting:meeting-standup" }!
        model.open(.meeting(id: "meeting-standup"))
        await model.delete(standup)
        #expect(model.destination == .newChat)
        #expect(client.state.meetings["meeting-standup"] == nil)
        model.stop()
    }

    @Test func renameTrimsAndSaves() async {
        let client = MockClient.demo()
        let model = ShellViewModel(client: client, appName: "App")
        await model.start()
        let chat = model.history.first { $0.id == "chat:chat-launch" }!
        await model.rename(chat, to: "  Launch  ")
        #expect(client.state.chats["chat-launch"]?.title == "Launch")
        #expect(model.history.contains { $0.title == "Launch" })
        model.stop()
    }

    @Test func failedDeleteShowsANoticeAndRestores() async {
        let client = MockClient.demo()
        client.update { $0.failures["deleteChat"] = ClientError(code: .database, detail: "x") }
        let model = ShellViewModel(client: client, appName: "App")
        await model.start()
        let chat = model.history.first { $0.id == "chat:chat-launch" }!
        await model.delete(chat)
        #expect(model.notice?.code == .database)
        #expect(model.history.contains { $0.id == chat.id })
        model.stop()
    }

    /// A page turns once its first view is read: the page before stays, only the sidebar moves; opened again, at once.
    @Test func aPageShowsOnceItIsReady() async {
        let model = ShellViewModel(client: MockClient.demo(), appName: "App")
        for destination in [Destination.chat(id: "chat-launch"), .meeting(id: "meeting-standup")] {
            model.newChat()
            model.open(destination)
            #expect(model.destination == destination)
            #expect(model.page == .newChat)
            // On a busy machine the page can turn while its first view is still being read.
            for _ in 0..<200 where model.page != destination || !model.isReady(destination) {
                try? await Task.sleep(for: .milliseconds(5))
            }
            #expect(model.page == destination)
            model.newChat()
            model.open(destination)
            #expect(model.page == destination)
        }
        #expect(!model.chatModel(for: .chat(id: "chat-launch")).turns.isEmpty)
        // From a pushed page too, unless it is Back.
        model.open(.image(path: "assets/a.png"))
        model.open(.dictations)
        #expect(model.page == .image(path: "assets/a.png"))
    }

    /// A source in the document on screen moves it, turning no page; the same source works again.
    @Test func aSourceInTheOpenDocumentMovesItInPlace() {
        let model = ShellViewModel(client: MockClient.demo(), appName: "App")
        let path = "assets/handbook.pdf"
        var visits: Set<Int?> = []
        for page in [12, 40, 40] {
            model.open(.document(path: path, place: DocumentPlace(page: page, quote: nil)))
            #expect(model.pagePath == [.newChat, .document(path: path)])
            #expect(model.knowledge.documentPlace(path: path)?.page == page)
            visits.insert(model.knowledge.documentPlace(path: path)?.visit)
        }
        #expect(visits.count == 3)
        model.closePage()
        #expect(model.destination == .newChat)
    }

    /// A to-do added from Spotlight is trimmed and due on its day; a blank one isn't saved.
    @Test func addedTodoIsTrimmedAndKeepsItsDay() async throws {
        let client = MockClient()
        let model = ShellViewModel(client: client, appName: "App")
        let day = Date(unixMs: 10_000_000)
        #expect(try await model.addTodo(text: "  Send the contract ", due: day))
        #expect(try await !model.addTodo(text: "  ", due: nil))
        let saved = try await client.listTodos(query: "", show: .open, meetingId: nil, limit: 10, offset: 0).items
        #expect(saved.map(\.text) == ["Send the contract"])
        #expect(saved.first?.due == TodoDue(day, hasTime: false))
    }

    /// Siri's search opens the palette on the words asked for.
    @Test func searchOpensOnItsWords() {
        let model = ShellViewModel(client: MockClient(), appName: "App")
        model.showSearch(for: "pricing")
        #expect(model.search?.query == "pricing")
    }

    /// The app's links do their job in the shell.
    @Test func linksRunTheirActions() async {
        let client = MockClient.demo()
        let model = ShellViewModel(client: client, appName: "App")
        await model.run(.stop)
        #expect(!client.state.calls.contains("stopRecording"))
        await model.run(.record)
        let recording = model.recorder.meetingId
        #expect(recording != nil)
        await model.run(.record)
        #expect(model.recorder.meetingId == recording)
        await model.run(.stop)
        #expect(model.recorder == .idle)

        await model.run(.settings)
        #expect(model.settings != nil)
        await model.run(.meeting(id: "meeting-standup"))
        #expect(model.settings == nil)
        #expect(model.destination == .meeting(id: "meeting-standup"))
        await model.run(.meeting(id: "gone"))
        #expect(model.linkFailure == "That meeting isn’t in App.")
        #expect(model.destination == .meeting(id: "meeting-standup"))
    }
}
