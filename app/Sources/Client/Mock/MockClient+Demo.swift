import Foundation

extension MockClient {
    /// A client with a few meetings, chats, to-dos and memories, for previews and the app's `--mock` mode.
    public static func demo(now: Date = Date()) -> MockClient {
        var state = MockState()
        let hour: TimeInterval = 3600
        let standup = MeetingDetail(
            id: "meeting-standup", title: "Weekly standup", inputSource: "systemAndMicrophone",
            status: MeetingStatus(status: "ready"), createdAt: now.addingTimeInterval(-2 * hour),
            updatedAt: now.addingTimeInterval(-hour), categories: ["Team"],
            transcript: Transcript(
                text: "[You] Let's review the launch plan.\n[Others] The beta ships Friday; docs are still open.",
                language: "en", model: "mock", createdAt: now.addingTimeInterval(-hour)),
            summary: MeetingSummary(
                overview: "The team reviewed the launch plan. The beta ships Friday.",
                data: SummaryContent(
                    overview: "The team reviewed the launch plan. The beta ships Friday.",
                    keyDiscussionPoints: ["Docs are still open"], decisionsMade: ["Ship the beta on Friday"],
                    actionItems: [.init(text: "Finish the docs", owner: "Sam")]
                ).json,
                createdAt: now.addingTimeInterval(-hour), updatedAt: now.addingTimeInterval(-hour)),
            recordings: [Recording(id: "rec-standup", filename: "standup.wav", durationSeconds: 1800, createdAt: now)],
            notes: [], todos: [])
        state.meetings[standup.id] = standup
        let review = MeetingDetail(
            id: "meeting-review", title: "Design review", status: MeetingStatus(status: "captured"),
            createdAt: now.addingTimeInterval(-26 * hour), updatedAt: now.addingTimeInterval(-26 * hour),
            categories: [],
            recordings: [Recording(id: "rec-review", filename: "review.wav", durationSeconds: 900, createdAt: now)],
            notes: [], todos: [])
        state.meetings[review.id] = review
        state.chats["chat-launch"] = Chat(
            id: "chat-launch", title: "Launch checklist", lastMessageAt: now.addingTimeInterval(-3 * hour),
            messages: [
                ChatMessage(
                    id: "m1", seq: 0, role: "user", text: "What's left before launch?",
                    createdAt: now.addingTimeInterval(-3 * hour)),
                ChatMessage(
                    id: "m2", seq: 1, role: "model", text: "The docs are still open; the beta ships Friday.",
                    provider: "mock", model: "mock", createdAt: now.addingTimeInterval(-3 * hour)),
            ])
        state.todos["todo-docs"] = TodoItem(
            id: "todo-docs", meetingId: standup.id, meetingTitle: standup.title, meetingCreatedAt: standup.createdAt,
            text: "Finish the docs", owner: "Sam", completed: false, source: "ai",
            createdAt: now.addingTimeInterval(-hour))
        state.memories["memory-role"] = Memory(
            id: "memory-role", text: "Leads the launch team.", source: "user", pinned: true, createdAt: now,
            updatedAt: now)
        state.providers["openai"] = Provider(provider: "openai", active: true, updatedAt: now)
        let chatChoice = ModelChoice(
            value: "openai:gpt-4.1-mini", provider: "openai", modelId: "gpt-4.1-mini", label: "GPT-4.1 mini",
            ready: true)
        state.modelChoices[.chat] = ModelChoices(
            groups: [ModelChoiceGroup(provider: "openai", title: "OpenAI", choices: [chatChoice])], needsSetup: [])
        state.settings["chatModel"] = #""openai:gpt-4.1-mini""#
        return MockClient(state: state)
    }
}
