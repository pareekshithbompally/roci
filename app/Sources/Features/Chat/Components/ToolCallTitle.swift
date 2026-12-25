import Client
import Foundation

/// A tool call's title, worded from the activity Rust read ("Searched meetings for “budget”", `server · tool`).
enum ToolCallTitle {
    private static let labels: [String: (running: String, done: String)] = [
        "roci_knowledge": ("Looking up", "Looked up"),
        "roci_knowledge.find.meetings": ("Searching meetings", "Searched meetings"),
        "roci_knowledge.find.meetings.list": ("Listing meetings", "Listed meetings"),
        "roci_knowledge.find.chats": ("Searching chats", "Searched chats"),
        "roci_knowledge.find.chats.list": ("Listing chats", "Listed chats"),
        "roci_knowledge.find.todos": ("Searching to-dos", "Searched to-dos"),
        "roci_knowledge.find.todos.list": ("Reading to-dos", "Read to-dos"),
        "roci_knowledge.find.memories": ("Searching memories", "Searched memories"),
        "roci_knowledge.find.memories.list": ("Reading memories", "Read memories"),
        "roci_knowledge.find.people_and_projects": ("Searching people and projects", "Searched people and projects"),
        "roci_knowledge.find.people_and_projects.list": ("Listing people and projects", "Listed people and projects"),
        "roci_knowledge.find.names_in_meetings": ("Searching names in meetings", "Searched names in meetings"),
        "roci_knowledge.find.names_in_meetings.list": ("Listing names in meetings", "Listed names in meetings"),
        "roci_knowledge.find.documents": ("Searching documents", "Searched documents"),
        "roci_knowledge.find.documents.list": ("Listing documents", "Listed documents"),
        "roci_knowledge.read.meeting": ("Retrieving meeting", "Retrieved meeting"),
        "roci_knowledge.read.chat": ("Retrieving chat", "Retrieved chat"),
        "roci_knowledge.read.document": ("Reading document", "Read document"),
        "roci_knowledge.read.entity": ("Looking up", "Looked up"),
        "roci_todo.create": ("Drafting to-do", "Drafted to-do"),
        "roci_todo.update": ("Drafting to-do change", "Drafted to-do change"),
        "roci_todo.delete": ("Drafting to-do removal", "Drafted to-do removal"),
        "roci_memory.create": ("Drafting memory", "Drafted memory"),
        "roci_memory.delete": ("Drafting memory removal", "Drafted memory removal"),
        "roci_people": ("Drafting changes to People", "Drafted changes to People"),
        "roci_people.create": ("Drafting card", "Drafted card"),
        "roci_people.update": ("Drafting card change", "Drafted card change"),
        "roci_people.combine": ("Drafting combined card", "Drafted combined card"),
        "roci_people.link": ("Drafting link to card", "Drafted link to card"),
        "roci_people.remove": ("Drafting card removal", "Drafted card removal"),
        "apple_notes.find": ("Searching notes", "Searched notes"),
        "apple_notes.read": ("Reading note", "Read note"),
        "apple_notes.create": ("Saving to Notes", "Saved to Notes"),
        "apple_notes.update": ("Updating note", "Updated note"),
        "apple_calendar.find": ("Checking calendar", "Checked calendar"),
        "apple_calendar.read": ("Reading event", "Read event"),
        "apple_calendar.create": ("Drafting event", "Drafted event"),
        "apple_calendar.update": ("Drafting event change", "Drafted event change"),
        "roci_settings.read": ("Reading settings", "Read settings"),
        "roci_settings.update": ("Drafting settings change", "Drafted settings change"),
        "roci_skill.find": ("Searching skills", "Searched skills"),
        "roci_skill.read": ("Reading skill", "Read skill"),
        "roci_skill.create": ("Drafting skill", "Drafted skill"),
        "roci_skill.update": ("Drafting skill change", "Drafted skill change"),
        "roci_skill.delete": ("Drafting skill removal", "Drafted skill removal"),
        "roci_routine.find": ("Searching routines", "Searched routines"),
        "roci_routine.read": ("Reading routine", "Read routine"),
        "roci_routine.create": ("Drafting routine", "Drafted routine"),
        "roci_routine.update": ("Drafting routine change", "Drafted routine change"),
        "roci_routine.delete": ("Drafting routine removal", "Drafted routine removal"),
        "roci_routine.run": ("Starting routine", "Started routine"),
        "roci_chart.chart": ("Drawing chart", "Drew chart"),
        "roci_chart.stats": ("Laying out figures", "Showed figures"),
        "roci_chart.table": ("Building table", "Showed table"),
        "roci_artifact.create": ("Building artifact", "Built artifact"),
        "roci_artifact.update": ("Updating artifact", "Updated artifact"),
        "roci_artifact.read": ("Reading artifact", "Read artifact"),
        "roci_image": ("Making image", "Made image"),
        "roci_audio": ("Making audio", "Made audio"),
        "tool_search": ("Finding tools", "Found tools"),
        "web_search": ("Searching the web", "Searched the web"),
        "web_search.site": ("Opening page", "Opened page"),
    ]

    /// How each key's subject reads after its verb.
    private static func detail(key: String, subject: String) -> String {
        switch key {
        case "roci_knowledge.find.meetings.list": String(localized: "(up to \(subject) meetings)")
        case "roci_knowledge.find.chats.list": String(localized: "(up to \(subject) chats)")
        case "roci_people": String(localized: "(\(subject) changes)")
        case "web_search.site": String(localized: "on \(subject)")
        case _
        where key.hasPrefix("roci_knowledge.find.") || key.hasSuffix(".find") || key == "tool_search"
            || key == "web_search":
            String(localized: "for \(quoted(subject))")
        default: quoted(subject)
        }
    }

    /// A call the model is still writing: what it is about to do, from its tool alone (its arguments aren't in yet).
    static func preparing(_ call: PreparingCall) -> String {
        if call.activity.key == "mcp" { return mcpName(call.name, server: call.activity.subject) + "…" }
        return preparingLabels[call.activity.key] ?? String(localized: "Preparing \(readable(call.name))…")
    }

    /// What each built-in tool is about to do, before its arguments say which way.
    private static let preparingLabels: [String: String] = [
        "roci_knowledge": String(localized: "Looking up…"),
        "roci_todo": String(localized: "Drafting a to-do…"),
        "roci_memory": String(localized: "Drafting a memory…"),
        "roci_people": String(localized: "Drafting changes to People…"),
        "apple_notes": String(localized: "Opening Notes…"),
        "apple_calendar": String(localized: "Opening Calendar…"),
        "roci_settings": String(localized: "Opening settings…"),
        "roci_skill": String(localized: "Opening skills…"),
        "roci_routine": String(localized: "Opening routines…"),
        "roci_chart": String(localized: "Preparing a view…"),
        "roci_artifact": String(localized: "Building an artifact…"),
        "roci_image": String(localized: "Making an image…"),
        "roci_audio": String(localized: "Making audio…"),
        "tool_search": String(localized: "Finding tools…"),
        "web_search": String(localized: "Searching the web…"),
    ]

    static func title(of call: ToolCall) -> String {
        let activity = call.activity
        if activity.key == "mcp" {
            let name = mcpName(call.name, server: activity.subject)
            if call.state == .failed { return String(localized: "\(name) failed") }
            return name + (call.isRunning ? "…" : "")
        }
        guard let label = labels[activity.key] else {
            if call.state == .failed { return String(localized: "\(readable(call.name)) failed") }
            let tool = readable(call.name)
            return call.isRunning ? String(localized: "Running \(tool)…") : String(localized: "Used \(tool)")
        }
        if call.state == .failed { return String(localized: "\(label.running) failed") }
        if call.output?.meta?.skipped == true { return String(localized: "\(label.running) skipped") }
        let verb = call.isRunning ? label.running : label.done
        let title = activity.subject.map { "\(verb) \(detail(key: activity.key, subject: $0))" } ?? verb
        return title + (call.isRunning ? "…" : "")
    }

    /// `server · tool`.
    private static func mcpName(_ name: String, server: String?) -> String {
        [server, readable(name)].compactMap { $0 }.joined(separator: " · ")
    }

    /// The symbol of an MCP server's tool.
    static let mcpSymbol = "puzzlepiece.extension"

    /// The call's symbol: an MCP server's tool, else what the built-in tool does.
    static func symbol(of call: ToolCall) -> String {
        symbol(name: call.name, activity: call.activity)
    }

    static func symbol(of call: PreparingCall) -> String {
        symbol(name: call.name, activity: call.activity)
    }

    private static func symbol(name: String, activity: ToolCall.Activity) -> String {
        if activity.key == "mcp" { return mcpSymbol }
        if activity.key.hasPrefix("roci_knowledge.read.") { return "doc.text" }
        return symbol(tool: name)
    }

    /// The symbol of one of the app's own tools, by the name Rust knows it by.
    static func symbol(tool name: String) -> String { symbols[name] ?? "globe" }

    private static let symbols = [
        "roci_knowledge": "magnifyingglass", "roci_todo": "checklist", "roci_memory": "brain",
        "roci_people": PeopleCopy.symbol,
        "roci_chart": "chart.bar", "roci_image": "photo", "roci_audio": "waveform", "roci_artifact": "macwindow",
        "roci_settings": "gearshape", "roci_skill": SessionSymbol.skill, "roci_routine": RoutinesCopy.symbol,
        "tool_search": "wrench.and.screwdriver",
        "apple_notes": AppleApp.notes.symbol, "apple_calendar": AppleApp.calendar.symbol,
    ]

    /// A subject in quotes, cut to a title's length.
    private static func quoted(_ text: String) -> String {
        let short = text.count > titleSubjectLimit ? String(text.prefix(titleSubjectLimit - 1)) + "…" : text
        return "“\(short)”"
    }

    private static let titleSubjectLimit = 60

    static func readable(_ name: String) -> String {
        name.replacingOccurrences(of: "_", with: " ")
    }
}
