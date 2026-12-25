import Client
import Foundation

/// The form's fields, for a new routine or one being edited.
struct RoutineFormDraft: Equatable {
    /// What starts it, before its details.
    enum Start: CaseIterable {
        case schedule, beforeMeeting, summaryReady, byHand
    }

    var id: String?
    var name = ""
    var start = Start.schedule
    /// 1 is Monday, 7 Sunday.
    var days: Set<Int> = [5]
    var time = Self.time(hour: 16, minute: 0)
    var leadMinutes = 15
    var skillId: String?
    var request = ""
    /// Empty: the chat model.
    var model = ""
    var tools: [String: ToolGrant] = ["roci_knowledge": .allow, "roci_todo": .allow]
    var notify = RoutineNotify.result
    var enabled = true

    init() {}

    /// Its fields as saved; what can't be read starts as a new one's.
    init(_ routine: Routine) {
        id = routine.id
        name = routine.name
        skillId = routine.skillId
        request = routine.request ?? ""
        model = routine.model ?? ""
        tools = routine.tools ?? tools
        notify = routine.notify
        enabled = routine.enabled
        take(routine.trigger)
    }

    private mutating func take(_ trigger: RoutineTrigger?) {
        switch trigger {
        case .schedule(let days, let hour, let minute):
            (start, self.days, time) = (.schedule, days, Self.time(hour: hour, minute: minute))
        case .beforeMeeting(let minutes): (start, leadMinutes) = (.beforeMeeting, minutes)
        case .summaryReady: start = .summaryReady
        case .byHand: start = .byHand
        case nil: break
        }
    }

    var isNew: Bool { id == nil }

    /// Nil until it has a name, something to do (its own words or a skill) and something to start it.
    var saved: RoutineDraft? {
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        let request = request.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty, skillId != nil || !request.isEmpty, start != .schedule || !days.isEmpty else { return nil }
        return RoutineDraft(
            id: id, name: name, skillId: skillId, request: request.isEmpty ? nil : request, trigger: trigger,
            model: model.isEmpty ? nil : model, tools: tools, notify: notify, enabled: enabled)
    }

    private var trigger: RoutineTrigger {
        switch start {
        case .schedule:
            let parts = Calendar.current.dateComponents([.hour, .minute], from: time)
            return .schedule(days: days, hour: parts.hour ?? 0, minute: parts.minute ?? 0)
        case .beforeMeeting: return .beforeMeeting(minutes: leadMinutes)
        case .summaryReady: return .summaryReady
        case .byHand: return .byHand
        }
    }

    /// Today at a time of day, for a picker or to word it.
    static func time(hour: Int, minute: Int) -> Date {
        Calendar.current.date(bySettingHour: hour, minute: minute, second: 0, of: .now) ?? .now
    }
}
