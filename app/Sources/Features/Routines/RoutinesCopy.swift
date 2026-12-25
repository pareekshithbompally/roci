import Client
import Foundation
import UI

/// What Routines says.
enum RoutinesCopy {
    static let title = String(localized: "Routines")
    static let symbol = "arrow.triangle.2.circlepath"
    static let empty = String(localized: "A routine does a job by itself: on a schedule, or around your meetings.")
    static let noMatch = String(localized: "Nothing matches.")
    static let search = String(localized: "Search Routines")
    static let loadFailed = String(localized: "Couldn’t load Routines.")
    static let gone = String(localized: "This routine was deleted.")
    static let showLabel = String(localized: "Show")
    static let more = String(localized: "More")

    static let new = String(localized: "New Routine")
    static let edit = String(localized: "Edit Routine")
    static let runNow = String(localized: "Run Now")
    static let editEllipsis = String(localized: "Edit…")
    static let turnOn = String(localized: "Turn On")
    static let turnOff = String(localized: "Turn Off")
    static let pauseAll = String(localized: "Pause All Routines")
    static let resumeAll = String(localized: "Resume All Routines")
    static let stop = String(localized: "Stop")

    // MARK: The list

    static let nameLabel = String(localized: "Name")
    static let whenLabel = String(localized: "When")
    static let none = "—"

    static func show(_ show: RoutinesShow) -> String {
        switch show {
        case .all: String(localized: "All")
        case .needsYou: String(localized: "Needs You")
        case .on: section(.on)
        case .off: section(.off)
        }
    }

    static func section(_ section: RoutineSection) -> String {
        switch section {
        case .needsYou: AgendaCopy.needsYou
        case .on: String(localized: "On")
        case .off: String(localized: "Off")
        }
    }

    /// "11 routines · next, Meeting Brief at 1:45 PM".
    static func subtitle(_ count: Int, more: Bool, isPaused: Bool, next: NextRoutineRun?) -> String {
        let counted =
            more
            ? String(localized: "\(count)+ routines")
            : count == 1 ? String(localized: "1 routine") : String(localized: "\(count) routines")
        let then = isPaused ? String(localized: "paused") : next.map(coming)
        return [counted, then].compactMap { $0 }.joined(separator: MenuOption.factSeparator)
    }

    private static func coming(_ next: NextRoutineRun) -> String {
        let time = next.at.formatted(date: .omitted, time: .shortened)
        if Calendar.current.isDateInToday(next.at) { return String(localized: "next, \(next.name) at \(time)") }
        let day = next.at.formatted(.dateTime.weekday(.abbreviated))
        return String(localized: "next, \(next.name) on \(day) at \(time)")
    }

    static func status(_ status: RoutineStatus) -> (title: String, tone: StatusBadge.Tone, symbol: String) {
        switch status {
        case .running: (String(localized: "Running"), .active, "circle.dotted")
        case .cantRun: (String(localized: "Can’t run"), .failure, "exclamationmark.triangle")
        case .needsApproval: (String(localized: "Needs approval"), .active, "hand.raised")
        case .failed: (String(localized: "Failed"), .failure, "exclamationmark.triangle")
        case .paused: (String(localized: "Paused"), .neutral, "pause")
        case .on: (String(localized: "On"), .success, "checkmark")
        case .off: (String(localized: "Off"), .neutral, "minus")
        }
    }

    /// What it last found, or what stops it; nil before its first run.
    static func lastResult(_ routine: Routine) -> String? {
        if routine.status == .cantRun, let missing = routine.missing.first { return self.missing(missing) }
        return routine.lastRun.map(headline)
    }

    static func missing(_ missing: RoutineMissing) -> String {
        switch missing {
        case .skill(let name): String(localized: "The skill “\(name)” is turned off")
        case .app(let name): String(localized: "\(name) isn’t connected")
        case .tool(let app?, let name): String(localized: "\(app) no longer has “\(name)”")
        case .tool(nil, let name): String(localized: "\(ToolWords.name(name)) isn’t available")
        case .unreadable: String(localized: "Its settings can’t be read. Edit it to fix it.")
        }
    }

    // MARK: What starts it

    /// "Fridays at 4:00 PM", "15 min before a meeting"; an unreadable one is a dash.
    static func when(_ trigger: RoutineTrigger?) -> String {
        switch trigger {
        case .schedule(let days, let hour, let minute): schedule(days, at: time(hour: hour, minute: minute))
        case .beforeMeeting(let minutes): String(localized: "\(minutes) min before a meeting")
        case .summaryReady: String(localized: "After each meeting")
        case .byHand: String(localized: "When you run it")
        case nil: none
        }
    }

    private static func schedule(_ days: Set<Int>, at time: String) -> String {
        switch days {
        case Set(1...7): return String(localized: "Every day at \(time)")
        case Set(1...5): return String(localized: "Weekdays at \(time)")
        case [6, 7]: return String(localized: "Weekends at \(time)")
        default: break
        }
        let calendar = Calendar.current
        if days.count == 1, let day = days.first {
            return String(localized: "\(calendar.weekdaySymbols[day % 7])s at \(time)")
        }
        let names = days.sorted().map { calendar.shortWeekdaySymbols[$0 % 7] }.joined(separator: ", ")
        return String(localized: "\(names) at \(time)")
    }

    private static func time(hour: Int, minute: Int) -> String {
        RoutineFormDraft.time(hour: hour, minute: minute).formatted(date: .omitted, time: .shortened)
    }

    static func symbol(_ trigger: RoutineTrigger?) -> String {
        switch trigger {
        case .schedule: "clock"
        case .beforeMeeting: "calendar"
        case .summaryReady: "waveform"
        case .byHand, nil: "play"
        }
    }

    // MARK: A routine

    static let whatItDoes = String(localized: "What it does")
    static let setup = String(localized: "Setup")
    static let runs = String(localized: "Runs")
    static let skill = String(localized: "Skill")
    static let uses = String(localized: "Uses")
    static let alsoTold = String(localized: "Also told")
    static let model = String(localized: "Model")
    static let notifyMe = String(localized: "Notify me")
    static let chatModel = String(localized: "Your chat model")
    static let whatToDo = String(localized: "What should it do?")
    static let status = String(localized: "Status")
    static let noSkill = String(localized: "None")
    static let newSkill = String(localized: "New Skill…")
    static let showSkill = String(localized: "Show Skill")

    /// The tools it is granted, its own by name and each app's once: "Meetings & Chats, To-dos, Linear".
    static func uses(_ tools: [String: ToolGrant]?) -> String {
        let names = (tools ?? [:]).keys.sorted().map { key in
            key.firstIndex(of: "/").map { String(key[..<$0]) } ?? ToolWords.name(key)
        }
        var seen: Set<String> = []
        let once = names.filter { seen.insert($0).inserted }
        return once.isEmpty ? String(localized: "Nothing") : once.joined(separator: ", ")
    }

    static func notify(_ notify: RoutineNotify) -> String {
        switch notify {
        case .result: String(localized: "When there’s a result")
        case .needsYou: String(localized: "Only when it needs me")
        case .never: String(localized: "Never")
        }
    }

    /// "Weekdays at 8:30 AM · next run tomorrow", or how it stands when it isn't simply on.
    static func line(_ routine: Routine) -> String {
        let state = routine.status == .on ? routine.nextRunAt.map(nextRun) : status(routine.status).title
        return [when(routine.trigger), state].compactMap(\.self).joined(separator: MenuOption.factSeparator)
    }

    private static func nextRun(_ date: Date) -> String {
        String(localized: "next run \(runDay(date))")
    }

    /// What a routine that never ran says: when it first will.
    static func firstRun(_ routine: Routine) -> String {
        guard routine.status == .on, let date = routine.nextRunAt else {
            return String(localized: "Its results will show here.")
        }
        let time = date.formatted(date: .omitted, time: .shortened)
        return String(localized: "First run \(runDay(date)) at \(time).")
    }

    private static func runDay(_ date: Date) -> String {
        let calendar = Calendar.current
        if calendar.isDateInToday(date) { return String(localized: "today") }
        if calendar.isDateInTomorrow(date) { return String(localized: "tomorrow") }
        return CalendarCopy.day(date)
    }

    // MARK: A run

    /// "Today at 8:30 AM · 41 s · $0.02".
    static func ran(_ run: RoutineRun) -> String {
        let time = run.createdAt.formatted(date: .omitted, time: .shortened)
        let isToday = Calendar.current.isDateInToday(run.createdAt)
        let at = String(localized: "\(isToday ? SharedCopy.today : SharedCopy.day(run.createdAt)) at \(time)")
        return [at, facts(run)].compactMap(\.self).joined(separator: MenuOption.factSeparator)
    }

    static func headline(_ run: RoutineRun) -> String {
        switch run.status {
        case .queued: String(localized: "Waiting to start")
        case .running: String(localized: "Running…")
        case .done: run.headline ?? String(localized: "Nothing to report")
        case .failed: run.error?.text ?? String(localized: "It couldn’t finish")
        case .stopped: String(localized: "Stopped")
        }
    }

    static func toApprove(_ count: Int) -> String { String(localized: "\(count) to approve") }

    /// How long it took and what it cost.
    static func facts(_ run: RoutineRun) -> String? {
        var facts: [String] = []
        if let started = run.startedAt, let finished = run.finishedAt {
            facts.append(ElapsedText.format(milliseconds: finished.timeIntervalSince(started) * 1_000))
        }
        if let cost = run.cost { facts.append(CostWords.cost(cost)) }
        return facts.isEmpty ? nil : facts.joined(separator: MenuOption.factSeparator)
    }

    /// The time today, else the day.
    static func when(_ date: Date) -> String {
        Calendar.current.isDateInToday(date)
            ? date.formatted(date: .omitted, time: .shortened) : SharedCopy.day(date)
    }

    /// A result's second line: when it ran, and what waits in it.
    static func resultSubtitle(_ run: RoutineRun) -> String {
        if run.status.isLive { return headline(run) }
        let at = (run.startedAt ?? run.createdAt).formatted(date: .abbreviated, time: .shortened)
        let waiting = run.waiting > 0 ? String(localized: "\(run.waiting) waiting for approval") : nil
        return [at, waiting].compactMap { $0 }.joined(separator: MenuOption.factSeparator)
    }

    static let instructionsGiven = String(localized: "What it was asked")
    static let failedTitle = String(localized: "This run didn’t finish")
    static let stoppedTitle = String(localized: "You stopped this run")

    // MARK: Deleting

    static func deleteQuestion(_ name: String) -> String { String(localized: "Delete “\(name)”?") }

    static func deleteMessage(_ contents: RoutineContents) -> String {
        guard contents.runs > 0 else { return String(localized: "It hasn’t run, so nothing else is deleted.") }
        let runs = contents.runs == 1 ? String(localized: "its run") : String(localized: "its \(contents.runs) runs")
        let results =
            contents.results == 1 ? String(localized: "1 result") : String(localized: "\(contents.results) results")
        let files = contents.files == 1 ? String(localized: "1 file") : String(localized: "\(contents.files) files")
        let gone =
            contents.files > 0
            ? String(localized: "This also deletes \(runs), with \(results) and \(files).")
            : String(localized: "This also deletes \(runs), with \(results).")
        guard contents.keptChats > 0 else { return gone }
        return gone + " " + String(localized: "Results you replied in stay, as chats.")
    }

    // MARK: Open at Login

    static let loginTitle = String(localized: "Open Roci at login?")
    static let loginMessage = String(localized: "Routines run only while Roci is open and your Mac is awake.")
    static let loginAccept = String(localized: "Open at Login")
}
