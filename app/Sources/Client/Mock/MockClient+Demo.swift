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
            phase: .ready, canRetranscribe: true, createdAt: now.addingTimeInterval(-2 * hour),
            updatedAt: now.addingTimeInterval(-hour), categories: ["Team"],
            turns: [
                Turn(speaker: "You", startMs: 0, text: "Let's review the launch plan."),
                Turn(speaker: "Others", startMs: 4_000, text: "The beta ships Friday; docs are still open."),
            ],
            summary: MeetingSummary(
                overview: "The team reviewed the launch plan. The beta ships Friday.",
                keyPoints: ["Docs are still open"], decisions: ["Ship the beta on Friday"],
                filledNotes: [FilledNote(note: "docs?", text: "Sam finishes the docs before Friday.")],
                updatedAt: now.addingTimeInterval(-hour)),
            recordings: [Recording(id: "rec-standup", filename: "standup.wav", durationSeconds: 1800, createdAt: now)],
            notes: MeetingNotes(text: "docs?"))
        state.meetings[standup.id] = standup
        let review = MeetingDetail(
            id: "meeting-review", title: "Design review", phase: .captured, nextStep: .transcribe,
            createdAt: now.addingTimeInterval(-26 * hour), updatedAt: now.addingTimeInterval(-26 * hour),
            categories: [],
            recordings: [Recording(id: "rec-review", filename: "review.wav", durationSeconds: 900, createdAt: now)])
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
        let prompts = ["A lighthouse at dusk, copper light on the water", "A fox in fresh snow", "A city map in ink"]
        for index in 0..<12 {
            let id = "image-\(index)"
            state.gallery[id] = GalleryItem(
                id: id, kind: .image, path: "assets/\(id).png", chatId: "chat-launch",
                createdAt: now.addingTimeInterval(-Double(index * 5) * hour),
                image: ImageFacts(
                    prompt: prompts[index % prompts.count], provider: "gemini", model: "imagen-4", aspectRatio: "16:9"),
                model: ModelCredit(
                    provider: "gemini", providerTitle: "Gemini", model: "imagen-4", label: "Imagen 4"))
        }
        state.gallery["speech-1"] = GalleryItem(
            id: "speech-1", kind: .audio, path: "assets/speech-1.wav",
            chatId: "chat-launch", durationSeconds: 42, createdAt: now.addingTimeInterval(-hour), deletable: true,
            text: "The docs are still open; the beta ships Friday.", voice: "Soprano 1.1", chatTitle: "Launch checklist"
        )
        state.integrations[.calendar] = IntegrationSetting(enabled: true)
        state.upcoming = demoWeek(now: now)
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
    /// This week's demo meetings, as Rust hands them to Upcoming: a recorded standup, a call to join, an all-day offsite.
    static func demoWeek(now: Date) -> [UpcomingEvent] {
        let calendar = Calendar.current
        let day = calendar.startOfDay(for: now)
        let hour: TimeInterval = 3600
        func occurrence(
            _ id: String, _ title: String, dayOffset: Int, start: Double, end: Double, color: String,
            allDay: Bool = false, url: String? = nil, meetingId: String? = nil, action: RecordAction? = nil
        ) -> UpcomingEvent {
            let base = calendar.date(byAdding: .day, value: dayOffset, to: day) ?? day
            let from = base.addingTimeInterval(start * hour)
            let to = base.addingTimeInterval(end * hour)
            let event = CalendarEvent(
                eventId: id, title: title, startDate: from.formatted(.iso8601), endDate: to.formatted(.iso8601),
                startMs: from.timeIntervalSince1970 * 1000, endMs: to.timeIntervalSince1970 * 1000, attendees: [],
                calendarName: color == "#3e63dd" ? "Work" : "Personal", calendarColor: color, isAllDay: allDay,
                isCancelled: false, isFree: false,
                meetingUrl: url, meetingProvider: url == nil ? nil : "Zoom")
            return UpcomingEvent(
                event: event, occurrenceKey: "\(id)@\(Int64(event.startMs))", meetingId: meetingId,
                invitees: ["Asha Rao", "Ben Ortiz"], moreInvitees: url == nil ? 0 : 2,
                notes: url == nil ? nil : "Walkthrough of the metering API and the pricing tiers.", action: action)
        }
        return [
            occurrence(
                "standup", "Standup", dayOffset: 0, start: 9, end: 9.5, color: "#3e63dd", meetingId: "meeting-standup"),
            occurrence(
                "demo", "Vendor demo", dayOffset: 0, start: 11, end: 12, color: "#3e63dd", url: "https://zoom.us/j/1",
                action: .joinAndRecord),
            occurrence("crit", "Design crit", dayOffset: 0, start: 11.5, end: 12.5, color: "#e5484d"),
            occurrence("offsite", "Offsite", dayOffset: 1, start: 0, end: 48, color: "#30a46c", allDay: true),
        ]
    }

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
