import Bindings
import Client
import Foundation

extension RoutineTrigger {
    init(_ value: Bindings.RoutineTrigger) {
        switch value {
        case .schedule(let days, let hour, let minute):
            self = .schedule(days: Set(days.map(Int.init)), hour: Int(hour), minute: Int(minute))
        case .beforeMeeting(let minutes): self = .beforeMeeting(minutes: Int(minutes))
        case .summaryReady: self = .summaryReady
        case .byHand: self = .byHand
        }
    }

    var bindings: Bindings.RoutineTrigger {
        switch self {
        case .schedule(let days, let hour, let minute):
            .schedule(
                days: days.sorted().map { UInt32(clamping: $0) }, hour: UInt32(clamping: hour),
                minute: UInt32(clamping: minute))
        case .beforeMeeting(let minutes): .beforeMeeting(minutes: UInt32(clamping: minutes))
        case .summaryReady: .summaryReady
        case .byHand: .byHand
        }
    }
}

extension ToolGrant {
    init(_ value: Bindings.ToolGrant) {
        switch value {
        case .allow: self = .allow
        case .ask: self = .ask
        }
    }

    var bindings: Bindings.ToolGrant {
        switch self {
        case .allow: .allow
        case .ask: .ask
        }
    }
}

extension RoutineNotify {
    init(_ value: Bindings.RoutineNotify) {
        switch value {
        case .result: self = .result
        case .needsYou: self = .needsYou
        case .never: self = .never
        }
    }

    var bindings: Bindings.RoutineNotify {
        switch self {
        case .result: .result
        case .needsYou: .needsYou
        case .never: .never
        }
    }
}

extension RoutineDraft {
    init(_ value: Bindings.RoutineDraft) {
        self.init(
            id: value.id, name: value.name, skillId: value.skillId, request: value.request,
            trigger: RoutineTrigger(value.trigger), model: value.model, tools: value.tools.mapValues(ToolGrant.init),
            notify: RoutineNotify(value.notify), enabled: value.enabled)
    }

    var bindings: Bindings.RoutineDraft {
        .init(
            id: id, name: name, skillId: skillId, request: request, trigger: trigger.bindings, model: model,
            tools: tools.mapValues(\.bindings), notify: notify.bindings, enabled: enabled)
    }
}

extension RoutineStatus {
    init(_ value: Bindings.RoutineStatus) {
        switch value {
        case .running: self = .running
        case .cantRun: self = .cantRun
        case .needsApproval: self = .needsApproval
        case .failed: self = .failed
        case .paused: self = .paused
        case .on: self = .on
        case .off: self = .off
        }
    }
}

extension RoutineSection {
    init(_ value: Bindings.RoutineSection) {
        switch value {
        case .needsYou: self = .needsYou
        case .on: self = .on
        case .off: self = .off
        }
    }
}

extension RoutineMissing {
    init(_ value: Bindings.RoutineMissing) {
        switch value {
        case .skill(let name): self = .skill(name: name)
        case .app(let name): self = .app(name: name)
        case .tool(let app, let name): self = .tool(app: app, name: name)
        case .unreadable: self = .unreadable
        }
    }
}

extension RoutinesShow {
    var bindings: Bindings.RoutinesShow {
        switch self {
        case .all: .all
        case .needsYou: .needsYou
        case .on: .on
        case .off: .off
        }
    }
}

extension Routine {
    init(_ value: Bindings.RoutineRow) {
        self.init(
            id: value.id, name: value.name, skillId: value.skillId, skillName: value.skillName,
            request: value.request, trigger: value.trigger.map(RoutineTrigger.init), model: value.model,
            tools: value.tools?.mapValues(ToolGrant.init), notify: RoutineNotify(value.notify),
            enabled: value.enabled, nextRunAt: value.nextRunAt.map(Date.init(unixMs:)),
            status: RoutineStatus(value.status), section: RoutineSection(value.section),
            missing: value.missing.map(RoutineMissing.init), lastRun: value.lastRun.map(RoutineRun.init))
    }
}

extension RoutinePage {
    init(_ value: Bindings.RoutinePage) {
        self.init(routines: value.rows.map(Routine.init), next: value.next)
    }
}

extension RoutineRun {
    init(_ value: Bindings.RoutineRun) {
        self.init(
            id: value.id, routineId: value.routineId, routineName: value.routineName,
            meetingTitle: value.meetingTitle, status: Status(value.status), headline: value.headline,
            error: value.error.map { ClientError(rawCode: $0, detail: "") },
            createdAt: Date(unixMs: value.createdAt), startedAt: value.startedAt.map(Date.init(unixMs:)),
            finishedAt: value.finishedAt.map(Date.init(unixMs:)), seen: value.seen, chatId: value.chatId,
            waiting: Int(value.waiting), cost: value.cost)
    }
}

extension RoutineRun.Status {
    init(_ value: Bindings.RunStatus) {
        switch value {
        case .queued: self = .queued
        case .running: self = .running
        case .done: self = .done
        case .failed: self = .failed
        case .stopped: self = .stopped
        }
    }
}

extension RunPage {
    init(_ value: Bindings.RunPage) {
        self.init(
            runs: value.runs.map(RoutineRun.init), next: value.next.map(ItemCursor.init), total: Int(value.total))
    }
}

extension NextRoutineRun {
    init(_ value: Bindings.NextRoutineRun) {
        self.init(name: value.name, at: Date(unixMs: value.at))
    }
}

extension RoutineContents {
    init(_ value: Bindings.RoutineContents) {
        self.init(
            runs: Int(value.runs), results: Int(value.results), files: Int(value.files),
            keptChats: Int(value.keptChats))
    }
}

extension RoutineTools {
    init(_ value: Bindings.RoutineTools) {
        self.init(
            builtIn: value.builtIn.map {
                BuiltIn(key: $0.key, available: $0.available, alwaysAsks: $0.alwaysAsks)
            },
            servers: value.servers.map(ChatToolsMenu.Server.init), leadMinutes: value.leadMinutes.map(Int.init))
    }
}

extension RoutineSettings {
    init(_ value: Bindings.RoutineSettings) {
        self.init(
            paused: value.paused, maxToolCalls: Int(value.maxToolCalls), maxMinutes: Int(value.maxMinutes),
            dailyCost: Int(value.dailyCost), toolCallOptions: value.toolCallOptions.map(Int.init),
            minuteOptions: value.minuteOptions.map(Int.init), dailyCostOptions: value.dailyCostOptions.map(Int.init))
    }
}

extension RoutineSettingsChange {
    var bindings: Bindings.RoutineSettingsChange {
        switch self {
        case .setPaused(let on): .setPaused(on: on)
        case .setMaxToolCalls(let calls): .setMaxToolCalls(calls: UInt32(clamping: calls))
        case .setMaxMinutes(let minutes): .setMaxMinutes(minutes: UInt32(clamping: minutes))
        case .setDailyCost(let dollars): .setDailyCost(dollars: UInt32(clamping: dollars))
        }
    }
}

extension RoutineChange {
    init(_ value: Bindings.RoutineChange) {
        self.init(
            routine: RoutineDraft(value.routine), original: value.original.map(RoutineDraft.init),
            skillName: value.skillName, modelName: value.modelName, newSkill: value.newSkill.map(SkillText.init))
    }
}
