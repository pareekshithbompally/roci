import Foundation

/// Routines in memory: the lists stay in step with each change; nothing runs by itself.
extension MockClient {
    public func listRoutines(show: RoutinesShow, after: String?, limit: Int) async throws -> RoutinePage {
        try await searchRoutines(query: "", show: show, after: after, limit: limit)
    }

    public func searchRoutines(
        query: String, show: RoutinesShow, after: String?, limit: Int
    ) async throws -> RoutinePage {
        try enter()
        let shown = store.withLock { state in
            let found = state.routines.map(Self.placed)
                .filter { Self.isShown($0, show) }
                .filter { query.isEmpty || $0.name.localizedCaseInsensitiveContains(query) }
            return RoutineSection.allCases.flatMap { section in found.filter { $0.section == section } }
        }
        let start = shown.firstIndex { $0.id == after }.map { $0 + 1 } ?? 0
        let page = Array(shown[start...].prefix(limit))
        return RoutinePage(routines: page, next: start + page.count < shown.count ? page.last?.id : nil)
    }

    /// `routine` in the section its state puts it in, as Rust does.
    private static func placed(_ routine: Routine) -> Routine {
        var placed = routine
        let needsYou = [.cantRun, .needsApproval, .failed].contains(routine.status)
        placed.section = needsYou ? .needsYou : routine.enabled ? .on : .off
        return placed
    }

    private static func isShown(_ routine: Routine, _ show: RoutinesShow) -> Bool {
        switch show {
        case .all: true
        case .needsYou: routine.section == .needsYou
        case .on: routine.enabled
        case .off: !routine.enabled
        }
    }

    public func countRoutines(show: RoutinesShow) async throws -> Int {
        try enter()
        return store.withLock { $0.routines.map(Self.placed).count { Self.isShown($0, show) } }
    }

    public func getNextRoutineRun() async throws -> NextRoutineRun? {
        try enter()
        return store.withLock { state in
            guard !state.routineSettings.paused else { return nil }
            let due = state.routines.filter(\.enabled).compactMap { routine in
                routine.nextRunAt.map { NextRoutineRun(name: routine.name, at: $0) }
            }
            return due.min { $0.at < $1.at }
        }
    }

    public func getRoutine(id: String) async throws -> Routine {
        try enter()
        guard let routine = store.withLock({ $0.routines.first { $0.id == id } }) else { throw notFound("routine") }
        return Self.placed(routine)
    }

    public func saveRoutine(_ draft: RoutineDraft) async throws -> String {
        try enter()
        let id = draft.id ?? UUID().uuidString
        store.withLock { state in
            var routine = Routine(
                id: id, name: draft.name, skillId: draft.skillId,
                skillName: state.skills.first { $0.id == draft.skillId }?.name ?? "", request: draft.request,
                trigger: draft.trigger, model: draft.model, tools: draft.tools, notify: draft.notify,
                enabled: draft.enabled, status: draft.enabled ? .on : .off)
            if let index = state.routines.firstIndex(where: { $0.id == id }) {
                routine.lastRun = state.routines[index].lastRun
                state.routines[index] = routine
            } else {
                state.routines.insert(routine, at: 0)
            }
        }
        send(.routinesChanged)
        return id
    }

    public func setRoutineEnabled(id: String, enabled: Bool) async throws {
        try enter()
        store.withLock { state in
            guard let index = state.routines.firstIndex(where: { $0.id == id }) else { return }
            state.routines[index].enabled = enabled
            // What waits for approval still waits while it is off, as Rust has it.
            if state.routines[index].status != .needsApproval { state.routines[index].status = enabled ? .on : .off }
        }
        send(.routinesChanged)
    }

    public func countRoutineContents(id: String) async throws -> RoutineContents {
        try enter()
        return store.withLock { state in
            let runs = state.routineRuns.filter { $0.routineId == id }
            return RoutineContents(runs: runs.count, results: runs.count { $0.chatId != nil })
        }
    }

    public func deleteRoutine(id: String) async throws {
        try enter()
        store.withLock { state in
            state.routines.removeAll { $0.id == id }
            state.routineRuns.removeAll { $0.routineId == id }
        }
        send(.routinesChanged)
    }

    /// Queues a run that stays queued: a test or a preview moves it on.
    public func runRoutine(id: String) async throws -> String {
        try enter()
        let run = store.withLock { state -> RoutineRun? in
            guard let index = state.routines.firstIndex(where: { $0.id == id }) else { return nil }
            let run = RoutineRun(
                id: UUID().uuidString, routineId: id, routineName: state.routines[index].name, status: .queued,
                createdAt: Date(), seen: false)
            state.routineRuns.insert(run, at: 0)
            state.routines[index].lastRun = run
            state.routines[index].status = .running
            return run
        }
        guard let run else { throw notFound("routine") }
        send(.runChanged(runId: run.id, routineId: id))
        return run.id
    }

    public func tryRoutine(messageId: String, callId: String) async throws -> String {
        try enter()
        guard let change = try findProposal(messageId: messageId, callId: callId).routine else {
            throw notFound("routine")
        }
        var draft = change.routine
        draft.enabled = false
        return try await runRoutine(id: saveRoutine(draft))
    }

    public func listRuns(routineId: String, before: ItemCursor?, limit: Int) async throws -> RunPage {
        try enter()
        let runs = store.withLock { $0.routineRuns.filter { $0.routineId == routineId } }
        let start = before.flatMap { cursor in runs.firstIndex { $0.id == cursor.id }.map { $0 + 1 } } ?? 0
        let page = Array(runs[start...].prefix(limit))
        let next = start + page.count < runs.count ? page.last.map { ItemCursor(at: $0.createdAt, id: $0.id) } : nil
        return RunPage(runs: page, next: next, total: runs.count)
    }

    public func getRun(id: String) async throws -> RoutineRun {
        try enter()
        guard let run = store.withLock({ $0.routineRuns.first { $0.id == id } }) else { throw notFound("run") }
        return run
    }

    public func stopRun(id: String) async throws {
        try enter()
        changeRun(id) { $0.status = .stopped }
    }

    public func retryRun(id: String) async throws {
        try enter()
        changeRun(id) { ($0.status, $0.error) = (.queued, nil) }
    }

    public func markRunSeen(id: String) async throws {
        try enter()
        changeRun(id) { $0.seen = true }
    }

    /// Changes a run wherever it is kept: the history, its routine's last and its chat's.
    private func changeRun(_ id: String, _ change: (inout RoutineRun) -> Void) {
        let changed = store.withLock { state -> RoutineRun? in
            guard let index = state.routineRuns.firstIndex(where: { $0.id == id }) else { return nil }
            change(&state.routineRuns[index])
            let run = state.routineRuns[index]
            for routine in state.routines.indices where state.routines[routine].lastRun?.id == id {
                state.routines[routine].lastRun = run
            }
            if let chat = run.chatId { state.chats[chat]?.run = run }
            return run
        }
        if let changed { send(.runChanged(runId: id, routineId: changed.routineId)) }
    }

    public func listRoutineTools() async throws -> RoutineTools {
        try enter()
        return store.withLock { $0.routineTools }
    }

    public func getRoutineSettings() async throws -> RoutineSettings {
        try enter()
        return store.withLock { $0.routineSettings }
    }

    public func updateRoutineSettings(_ change: RoutineSettingsChange) async throws {
        try enter()
        store.withLock { state in
            switch change {
            case .setPaused(let paused):
                state.routineSettings.paused = paused
                for index in state.routines.indices where state.routines[index].enabled {
                    let status = state.routines[index].status
                    if status == .on || status == .paused { state.routines[index].status = paused ? .paused : .on }
                }
            case .setMaxToolCalls(let calls): state.routineSettings.maxToolCalls = calls
            case .setMaxMinutes(let minutes): state.routineSettings.maxMinutes = minutes
            case .setDailyCost(let dollars): state.routineSettings.dailyCost = dollars
            }
        }
        send(.settingChanged(.routines))
        send(.routinesChanged)
    }
}

extension MockState {
    /// The chats lists show: a routine's result only once the user replied in it, as Rust lists them.
    var listedChats: [Chat] {
        chats.values.filter { chat in
            chat.run == nil || chatMessages[chat.id, default: []].contains { $0.role == "user" && !$0.isRunTask }
        }
    }

    /// A few routines in the states the list shows, each with a run.
    mutating func addDemoRoutines(now: Date) {
        let day: TimeInterval = 86_400
        func run(
            _ id: String, _ routine: (id: String, name: String), daysAgo: Double, status: RoutineRun.Status = .done,
            headline: String? = nil, error: ClientError? = nil, seen: Bool = true, waiting: Int = 0,
            chatId: String? = nil
        ) -> RoutineRun {
            let at = now.addingTimeInterval(-daysAgo * day)
            return RoutineRun(
                id: id, routineId: routine.id, routineName: routine.name, status: status, headline: headline,
                error: error, createdAt: at, startedAt: at,
                finishedAt: status.isLive ? nil : at.addingTimeInterval(72), seen: seen, chatId: chatId,
                waiting: waiting, cost: 0.04)
        }
        let review = (id: "routine-review", name: "Weekly Review")
        let plan = (id: "routine-plan", name: "Morning Plan")
        let follow = (id: "routine-follow", name: "Meeting Follow-Through")
        let sprint = (id: "routine-sprint", name: "Sprint Notes")
        routineRuns = [
            run(
                "run-review", review, daysAgo: 0.2, headline: "3 to-dos slipped, and Beta Launch went quiet",
                seen: false, waiting: 1, chatId: "chat-review"),
            run("run-plan", plan, daysAgo: 0.4, headline: "Two meetings, and the docs are late"),
            run("run-plan-old", plan, daysAgo: 1.4),
            run("run-sprint", sprint, daysAgo: 3, status: .failed, error: ClientError(code: .network, detail: "")),
        ]
        let task = ChatMessage(id: "rr1", role: "user", text: "Weekly Review", isRunTask: true, createdAt: now)
        let result = ChatMessage(
            id: "rr2", role: "model",
            text: "**Settled:** the beta ships Friday.\n\n**Slipped:** the docs, the video and the invite list.",
            provider: "mock", model: "mock", createdAt: now)
        chats["chat-review"] = Chat(
            id: "chat-review", title: review.name, lastMessageAt: now, run: routineRuns.first)
        chatMessages["chat-review"] = [task, result]
        let reads: [String: ToolGrant] = ["roci_knowledge": .allow, "roci_todo": .allow]
        let weekdays = Set(1...5)
        routines = [
            Routine(
                id: review.id, name: review.name, skillId: "app-weekly-review", skillName: "Weekly Review",
                trigger: .schedule(days: [5], hour: 16, minute: 0), tools: reads,
                nextRunAt: now.addingTimeInterval(3 * day), status: .needsApproval, lastRun: routineRuns[0]),
            Routine(
                id: plan.id, name: plan.name, skillId: "app-weekly-review", skillName: "Morning Plan",
                trigger: .schedule(days: weekdays, hour: 8, minute: 30), tools: reads,
                nextRunAt: now.addingTimeInterval(day / 2), lastRun: routineRuns[1]),
            Routine(
                id: sprint.id, name: sprint.name, skillId: "skill-digest", skillName: "Customer Digest",
                trigger: .schedule(days: [5], hour: 14, minute: 0), tools: reads.merging(["Linear/list": .ask]) { $1 },
                status: .cantRun, missing: [.app(name: "Linear")], lastRun: routineRuns[3]),
            Routine(
                id: follow.id, name: follow.name, skillId: "app-weekly-review", skillName: "Meeting Follow-Through",
                trigger: .summaryReady, tools: reads, enabled: false, status: .off),
        ]
        routineTools = RoutineTools(
            builtIn: [
                .init(key: "roci_knowledge"), .init(key: "roci_todo", alwaysAsks: true),
                .init(key: "roci_memory", alwaysAsks: true), .init(key: "apple_calendar", alwaysAsks: true),
                .init(key: "web_search"), .init(key: "roci_artifact"),
            ],
            servers: chatTools.servers)
    }
}
