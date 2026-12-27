import Foundation

extension MockClient {
    /// A reply's work in several steps: it thinks, searches the meetings, then the web.
    private static let demoWork: [ChatPart] = [
        .reasoning("The launch came up in the standup. I’ll look there first, then check the release notes."),
        .tool(
            ToolCall(
                id: "call-find", name: "roci_knowledge",
                activity: .init(key: "roci_knowledge.find.meetings", subject: "launch"),
                arguments: [.init(name: "query", value: "launch"), .init(name: "limit", value: "5")], state: .done,
                output: .init(
                    content: "2 meetings",
                    meta: ToolResultMeta(
                        toolName: "roci_knowledge", executionMs: 420,
                        meetings: [
                            .init(id: "meeting-standup", title: "Weekly standup", date: "Today"),
                            .init(id: "meeting-review", title: "Design review", date: "Yesterday"),
                        ])))),
        .tool(
            ToolCall(
                id: "call-web", name: "web_search", activity: .init(key: "web_search", subject: "beta checklist"),
                arguments: [.init(name: "query", value: "beta checklist")], state: .done,
                output: .init(
                    content: "A beta needs release notes, a help page and a way to send feedback.",
                    meta: ToolResultMeta(toolName: "web_search", executionMs: 910)))),
        .source(WebSource(url: "https://example.com/beta", title: "Beta checklist")),
    ]

    /// A client with a few meetings, chats, to-dos and memories, for previews and the app's `--mock` mode.
    public static func demo(now: Date = Date()) -> MockClient {
        var state = MockState()
        state.streamsLikeAModel = true
        state.replySuggestions = MockClient.demoSuggestions
        state.dictations = [
            "dictation-1": Dictation(
                id: "dictation-1", text: "Thanks for the quick call. I’ll send the updated numbers by noon.",
                createdAt: now - 3_600),
            "dictation-2": Dictation(
                id: "dictation-2", text: "Pick up the parcel before six.", createdAt: now - 90_000),
        ]
        let hour: TimeInterval = 3600
        let standup = MeetingDetail(
            id: "meeting-standup", title: "Weekly standup", inputSource: "systemAndMicrophone",
            phase: .ready, canRetranscribe: true, isTextSettled: true, canRestore: true,
            transcriptModel: ModelRef(provider: "on-device", model: "parakeet-unified-en"),
            names: ["Sam Rivera", "Priya Shah"], createdAt: now.addingTimeInterval(-2 * hour),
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
        state.addDemoSpeech()
        let review = MeetingDetail(
            id: "meeting-review", title: "Design review", phase: .captured, nextStep: .transcribe,
            createdAt: now.addingTimeInterval(-26 * hour), updatedAt: now.addingTimeInterval(-26 * hour),
            categories: [],
            recordings: [Recording(id: "rec-review", filename: "review.wav", durationSeconds: 900, createdAt: now)])
        state.meetings[review.id] = review
        state.chats["chat-launch"] = Chat(
            id: "chat-launch", title: "Launch checklist", lastMessageAt: now.addingTimeInterval(-3 * hour))
        state.chatMessages["chat-launch"] = [
            ChatMessage(
                id: "m1", role: "user", text: "What's left before launch?",
                createdAt: now.addingTimeInterval(-3 * hour)),
            ChatMessage(
                id: "m2", role: "model", text: "The docs are still open; the beta ships Friday.",
                parts: demoWork + [.text("The docs are still open; the beta ships Friday.")], provider: "mock",
                model: "mock", createdAt: now.addingTimeInterval(-3 * hour)),
        ]
        state.addDemoArtifacts(chatId: "chat-launch", now: now)
        for (index, ask) in ["Show me how a pendulum swings", "And how compound interest grows?"].enumerated() {
            let id = index == 0 ? "artifact-0" : "artifact-2"
            let said = index == 0 ? "Drag the length and watch the swing slow." : "Move the sliders to see it bend."
            let parts = [state.demoArtifactCall(id), ChatPart.text(said)].compactMap(\.self)
            let asked = now.addingTimeInterval(-2 * hour)
            state.chatMessages["chat-launch"]? += [
                ChatMessage(id: "a\(index)u", role: "user", text: ask, createdAt: asked),
                ChatMessage(
                    id: "a\(index)m", role: "model", text: said, parts: parts, provider: "mock", model: "mock",
                    createdAt: asked),
            ]
        }
        state.chats["chat-formulas"] = Chat(
            id: "chat-formulas", title: "Navier–Stokes", lastMessageAt: now.addingTimeInterval(-30 * hour))
        state.chatMessages["chat-formulas"] = [
            ChatMessage(
                id: "f1", role: "user", text: "Explain the Navier–Stokes equation",
                createdAt: now.addingTimeInterval(-30 * hour)),
            ChatMessage(
                id: "f2", role: "model", text: demoFormulas, provider: "mock", model: "mock",
                createdAt: now.addingTimeInterval(-30 * hour)),
        ]
        state.todos["todo-docs"] = TodoItem(
            id: "todo-docs", meetingId: standup.id, meetingTitle: standup.title, meetingCreatedAt: standup.createdAt,
            text: "Finish the docs", owner: "Sam", completed: false, source: "ai",
            createdAt: now.addingTimeInterval(-hour))
        state.memories["memory-role"] = Memory(
            id: "memory-role", text: "Leads the launch team.", source: "user", pinned: true, createdAt: now,
            updatedAt: now)
        state.skills = [
            Skill(
                id: "skill-digest", name: "Customer Digest",
                description: "Sums up what customers asked for this week. Use for customer updates.",
                body: "Goal\nTell me what customers asked for this week."),
            Skill(id: "skill-status", name: "Status Update", body: "Write my weekly status update.", enabled: false),
            Skill(
                id: "app-weekly-review", name: "Weekly Review",
                description: "Shows what a week decided and what it dropped. Use for a weekly review.",
                purpose: "Shows what a week decided and what it dropped.",
                body: "Goal\nShow what this week settled and what it dropped.", source: .app),
        ]
        addDemoEntities(to: &state, standup: standup, review: review)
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
            chatId: "chat-launch", durationSeconds: 42, createdAt: now.addingTimeInterval(-hour),
            text: "The docs are still open; the beta ships Friday.", voice: "Soprano 1.1", chatTitle: "Launch checklist"
        )
        state.integrations[.calendar] = IntegrationSetting(enabled: true)
        state.upcoming = demoWeek(now: now)
        state.addDemoProviders(now: now)
        state.modelChoices[.chat] = demoChatChoices
        state.addDemoVoices(now: now)
        state.defaultModels.chatModel = "openai:gpt-4.1-mini"
        state.attachOptions.takesImages = true
        state.chatTools.servers = [
            .init(
                name: "Docs", status: .connected,
                tools: [
                    .init(key: "docs/search", name: "search", on: true),
                    .init(key: "docs/save_page", name: "save_page", writes: true, on: true),
                ]),
            .init(
                name: "Web Reader", status: .connected, tools: [.init(key: "web/read", name: "read_page", on: false)]),
        ]
        state.codingAgents = [CodingAgentKind.claudeCode, .codex].map {
            CodingAgent(id: $0, installed: true, registration: .none, configPath: "~/.\($0.rawValue)", available: true)
        }
        state.addDemoRoutines(now: now)
        return MockClient(state: state)
    }

    /// A chat menu with what a real one has: two providers, models that see, use tools and think, one that needs setup.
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

    /// Who and what the demo's meetings are about: their pages, the graph, a brief and each meeting's relations.
    private static func addDemoEntities(to state: inout MockState, standup: MeetingDetail, review: MeetingDetail) {
        state.meetings[standup.id]?.guests = ["Sam Rivera", "Asha Rao"]
        let meetings = [standup, review].map { MeetingRef(id: $0.id, title: $0.title, createdAt: $0.createdAt) }
        let sam = Entity(id: "entity-sam", name: "Sam Rivera", entityType: "person", meetings: 2)
        let asha = Entity(id: "entity-asha", name: "Asha Rao", entityType: "person", meetings: 1)
        let crestline = Entity(id: "entity-crestline", name: "Crestline", entityType: "organization", meetings: 1)
        let launch = Entity(id: "entity-launch", name: "Beta Launch", entityType: "project", meetings: 2)
        let everyone = [sam, launch, asha, crestline]
        let todos = state.todos.values.filter { $0.owner == "Sam" }
        let yours = state.todos.values.filter { ($0.owner ?? "You") == "You" && $0.meetingId != nil && !$0.completed }
        func relation(_ words: String, _ other: Entity, outgoing: Bool = true) -> EntityRelation {
            EntityRelation(
                relation: words, otherId: other.id, other: other.name, otherType: other.entityType, outgoing: outgoing,
                meeting: meetings[0])
        }
        let relations = [
            sam.id: [relation("writes the docs for", launch)],
            launch.id: [relation("writes the docs for", sam, outgoing: false), relation("is for", crestline)],
            asha.id: [relation("works at", crestline)],
            crestline.id: [relation("works at", asha, outgoing: false), relation("is for", launch, outgoing: false)],
        ]
        let profiles = [
            sam.id: EntityProfile(
                name: sam.name, otherNames: ["Sam"], emails: ["sam@example.com"], organization: crestline.name,
                role: "Engineer"),
            asha.id: EntityProfile(name: asha.name, organization: crestline.name),
            launch.id: EntityProfile(name: launch.name, organization: crestline.name),
        ]
        for entity in everyone {
            let isSam = entity == sam
            let related = relations[entity.id] ?? []
            state.entities[entity.id] = EntityDetail(
                entity: entity, profile: profiles[entity.id] ?? EntityProfile(name: entity.name),
                facts: isSam ? ["Prefers Slack over email."] : [],
                factCount: isSam ? 1 : 0, memoryCount: isSam ? 1 : 0, openTodos: isSam ? todos : [],
                openTodoCount: isSam ? todos.count : 0,
                yourTodos: isSam ? yours : [], yourTodoCount: isSam ? yours.count : 0,
                lastMeeting: meetings.first,
                belongsTo: entity.entityType == "person" ? related.first { $0.otherType == "organization" } : nil,
                relations: related, relationCount: related.count, meetings: Array(meetings.prefix(entity.meetings)))
        }
        state.selfGuess = asha.id
        state.personBriefs = [
            PersonBrief(
                person: sam, theirTodos: todos, yourTodos: [], lastMeeting: meetings[0],
                facts: ["Prefers Slack over email."])
        ]
        state.meetingRelations[standup.id] = MeetingRelations(
            entities: everyone,
            mentioned: [
                EntityRef(name: "Noor", entityType: "person"),
                EntityRef(name: "Lakeside Labs", entityType: "organization"),
            ], shared: [SharedMeeting(meeting: meetings[1], names: [sam.name, launch.name])],
            similar: [])
        state.heardNames = [
            HeardName(name: "Noor", entityType: "person", meetings: 2, lastMeeting: meetings[0], openTodos: 1),
            HeardName(name: "Lakeside Labs", entityType: "organization", meetings: 1, lastMeeting: meetings[0]),
        ]
        let nodes =
            everyone.map { GraphNode(id: $0.id, label: $0.name, kind: $0.entityType, rank: 0.2) }
            + meetings.map { GraphNode(id: $0.id, label: $0.title, kind: "meeting", rank: 0.1) }
        let discussed = everyone.flatMap { entity in
            meetings.prefix(entity.meetings).map { GraphEdge(source: $0.id, target: entity.id, relation: "discussed") }
        }
        let stated = everyone.flatMap { entity in
            (relations[entity.id] ?? []).filter(\.outgoing)
                .map { GraphEdge(source: entity.id, target: $0.otherId, relation: $0.relation) }
        }
        state.knowledgeGraph = KnowledgeGraph(nodes: nodes, edges: discussed + stated)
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
                    provider: "openai", title: "OpenAI", kind: .cloud,
                    choices: [
                        choice(
                            "openai", "gpt-4.1-mini", "GPT-4.1 mini", profile([.image], tools: true, reasoning: false)),
                        choice("openai", "gpt-4.1", "GPT-4.1", profile([.image, .pdf], tools: true, reasoning: false)),
                        choice("openai", "o4-mini", "o4-mini", profile([.image], tools: true, reasoning: true)),
                    ]),
                ModelChoiceGroup(
                    provider: "anthropic", title: "Anthropic", kind: .cloud,
                    choices: [
                        choice(
                            "anthropic", "claude-sonnet-4-5", "Claude Sonnet 4.5",
                            profile([.image, .pdf], tools: true, reasoning: true)),
                        choice(
                            "anthropic", "claude-haiku-4-5", "Claude Haiku 4.5",
                            profile([.image], tools: true, reasoning: false)),
                    ]),
                ModelChoiceGroup(
                    provider: "gemini", title: "Gemini", kind: .cloud, choices: [],
                    needsSetup: [
                        ModelChoice(
                            value: "gemini:gemini-2.5-pro", provider: "gemini", modelId: "gemini-2.5-pro",
                            label: "Gemini 2.5 Pro", ready: false,
                            step: .addApiKey(provider: "gemini", title: "Gemini"), logo: "gemini")
                    ]),
            ])
    }

    /// A reply with formulas in a line and on their own, and a code block that names no language.
    private static let demoFormulas = #"""
        Newton's second law for a small parcel of fluid, with constant density \(\rho\) and viscosity \(\mu\):

        $$\rho\left(\frac{\partial \mathbf{u}}{\partial t} + (\mathbf{u}\cdot\nabla)\mathbf{u}\right) = -\nabla p + \mu\nabla^2\mathbf{u} + \mathbf{f}$$

        Mass is conserved, so \(\nabla\cdot\mathbf{u} = 0\). One step of a solver:

        ```
        u = u + dt * (viscosity - advection + force)
        u = project(u)
        ```
        """#
}

extension MockClient {
    /// The demo's finished meeting, for a component's preview.
    public var demoMeeting: MeetingDetail? { state.meetings["meeting-standup"] }
}

extension MockState {
    /// Two speech models, one here and one a provider's, a summary model, and two spoken languages.
    fileprivate mutating func addDemoSpeech() {
        speechModels = [
            SpeechModelOption(
                provider: "on-device", providerTitle: "On this device", model: "parakeet-unified-en",
                label: "Parakeet", ready: true, live: true, terms: .boosted),
            SpeechModelOption(
                provider: "openai", providerTitle: "OpenAI", model: "gpt-transcribe", label: "GPT Transcribe",
                ready: true, live: false, terms: .prompted, sendsAudio: true),
        ]
        modelChoices[.transcribe] = ModelChoices(
            groups: speechModels.map { model in
                ModelChoiceGroup(
                    provider: model.provider, title: model.providerTitle,
                    kind: model.provider == "on-device" ? .onDevice : .cloud,
                    choices: [
                        ModelChoice(
                            value: "\(model.provider):\(model.model)", provider: model.provider, modelId: model.model,
                            label: model.label, ready: model.ready, logo: model.provider)
                    ])
            })
        defaultModels.transcription = ModelRef(provider: "on-device", model: "parakeet-unified-en")
        personalization.languages = [
            SpokenLanguage(code: "en", spoken: true), SpokenLanguage(code: "hi", spoken: true),
        ]
    }
}
