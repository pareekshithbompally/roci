import Foundation

extension MockClient {
    /// A client with a few meetings, chats, to-dos and memories, for previews and the app's `--mock` mode.
    public static func demo(now: Date = Date()) -> MockClient {
        var state = MockState()
        state.streamsLikeAModel = true
        state.replySuggestions = MockClient.demoSuggestions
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
                    id: "m1", role: "user", text: "What's left before launch?",
                    createdAt: now.addingTimeInterval(-3 * hour)),
                ChatMessage(
                    id: "m2", role: "model", text: "The docs are still open; the beta ships Friday.",
                    provider: "mock", model: "mock", createdAt: now.addingTimeInterval(-3 * hour)),
            ])
        state.todos["todo-docs"] = TodoItem(
            id: "todo-docs", meetingId: standup.id, meetingTitle: standup.title, meetingCreatedAt: standup.createdAt,
            text: "Finish the docs", owner: "Sam", completed: false, source: "ai",
            createdAt: now.addingTimeInterval(-hour))
        state.memories["memory-role"] = Memory(
            id: "memory-role", text: "Leads the launch team.", source: "user", pinned: true, createdAt: now,
            updatedAt: now)
        state.providerSettings.providers = [
            ProviderSetting(provider: "openai", title: "OpenAI", saved: true, active: true, status: .on),
            ProviderSetting(provider: "anthropic", title: "Anthropic", saved: true, active: true, status: .on),
        ]
        state.modelChoices[.chat] = demoChatChoices
        state.defaultModels.chatModel = "openai:gpt-4.1-mini"
        state.codingAgents = [CodingAgentKind.claudeCode, .codex].map {
            CodingAgent(id: $0, installed: true, registration: .none, configPath: "~/.\($0.rawValue)", available: true)
        }
        return MockClient(state: state)
    }

    /// A chat menu with what a real one has: two providers, models that see, use tools and think, one that needs setup.
    static var demoChatChoices: ModelChoices {
        let catalog = FactSources(
            input: .catalog, output: .catalog, tools: .catalog, reasoning: .catalog, contextTokens: .catalog)
        func profile(_ input: [Modality], tools: Bool, reasoning: Bool) -> ModelProfile {
            ModelProfile(
                input: [.text] + input, output: [.text], tools: tools, reasoning: reasoning, known: true,
                sourceOf: catalog, correctedInputs: [])
        }
        func choice(_ provider: String, _ id: String, _ label: String, _ profile: ModelProfile) -> ModelChoice {
            ModelChoice(
                value: "\(provider):\(id)", provider: provider, modelId: id, label: label, ready: true,
                logo: provider, profile: profile)
        }
        return ModelChoices(
            groups: [
                ModelChoiceGroup(
                    provider: "openai", title: "OpenAI",
                    choices: [
                        choice(
                            "openai", "gpt-4.1-mini", "GPT-4.1 mini", profile([.image], tools: true, reasoning: false)),
                        choice("openai", "gpt-4.1", "GPT-4.1", profile([.image, .pdf], tools: true, reasoning: false)),
                        choice("openai", "o4-mini", "o4-mini", profile([.image], tools: true, reasoning: true)),
                    ]),
                ModelChoiceGroup(
                    provider: "anthropic", title: "Anthropic",
                    choices: [
                        choice(
                            "anthropic", "claude-sonnet-4-5", "Claude Sonnet 4.5",
                            profile([.image, .pdf], tools: true, reasoning: true)),
                        choice(
                            "anthropic", "claude-haiku-4-5", "Claude Haiku 4.5",
                            profile([.image], tools: true, reasoning: false)),
                    ]),
                ModelChoiceGroup(
                    provider: "gemini", title: "Gemini", choices: [],
                    needsSetup: [
                        ModelChoice(
                            value: "gemini:gemini-2.5-pro", provider: "gemini", modelId: "gemini-2.5-pro",
                            label: "Gemini 2.5 Pro", ready: false,
                            step: .addApiKey(provider: "gemini", title: "Gemini"), logo: "gemini")
                    ]),
            ])
    }
}
