import Client
import Foundation

/// A tool call's title, worded from the activity Rust read ("Searched meetings for “budget”", `server · tool`).
enum ToolCallTitle {
    private static let labels: [String: (running: String, done: String)] = [
        "find.meetings": ("Searching meetings", "Searched meetings"),
        "find.meetings.list": ("Listing meetings", "Listed meetings"),
        "find.chats": ("Searching chats", "Searched chats"),
        "find.chats.list": ("Listing chats", "Listed chats"),
        "find.todos": ("Searching to-dos", "Searched to-dos"),
        "find.todos.list": ("Reading to-dos", "Read to-dos"),
        "find.memories": ("Searching memories", "Searched memories"),
        "find.memories.list": ("Reading memories", "Read memories"),
        "find.people_and_projects": ("Searching people and projects", "Searched people and projects"),
        "find.people_and_projects.list": ("Listing people and projects", "Listed people and projects"),
        // Chats saved before the scope was renamed.
        "find.knowledge": ("Searching people and projects", "Searched people and projects"),
        "find.knowledge.list": ("Listing people and projects", "Listed people and projects"),
        "find.documents": ("Searching documents", "Searched documents"),
        "find.documents.list": ("Listing documents", "Listed documents"),
        "read.meeting": ("Retrieving meeting", "Retrieved meeting"),
        "read.chat": ("Retrieving chat", "Retrieved chat"),
        "read.document": ("Reading document", "Read document"),
        "read.entity": ("Looking up", "Looked up"),
        "suggest_todo.add": ("Drafting to-do", "Drafted to-do"),
        "suggest_todo.update": ("Drafting to-do change", "Drafted to-do change"),
        "suggest_todo.delete": ("Drafting to-do removal", "Drafted to-do removal"),
        "suggest_memory.save": ("Drafting memory", "Drafted memory"),
        "suggest_memory.forget": ("Drafting memory removal", "Drafted memory removal"),
        "apple_notes.find": ("Searching notes", "Searched notes"),
        "apple_notes.read": ("Reading note", "Read note"),
        "apple_notes.create": ("Saving to Notes", "Saved to Notes"),
        "apple_notes.update": ("Updating note", "Updated note"),
        "apple_calendar.find": ("Checking calendar", "Checked calendar"),
        "apple_calendar.read": ("Reading event", "Read event"),
        "apple_calendar.create": ("Drafting event", "Drafted event"),
        "apple_calendar.update": ("Drafting event change", "Drafted event change"),
        "roci_settings.read": ("Reading settings", "Read settings"),
        "roci_settings.suggest": ("Drafting settings change", "Drafted settings change"),
        "show.chart": ("Drawing chart", "Drew chart"),
        "show.stats": ("Laying out figures", "Showed figures"),
        "show.table": ("Building table", "Showed table"),
        "generate_image": ("Making image", "Made image"),
        "generate_audio": ("Making audio", "Made audio"),
        "tool_search": ("Finding tools", "Found tools"),
        "web_search": ("Searching the web", "Searched the web"),
        "web_search.site": ("Opening page", "Opened page"),
    ]

    /// How each key's subject reads after its verb.
    private static func detail(key: String, subject: String) -> String {
        switch key {
        case "find.meetings.list": String(localized: "(up to \(subject) meetings)")
        case "find.chats.list": String(localized: "(up to \(subject) chats)")
        case "web_search.site": String(localized: "on \(subject)")
        case _ where key.hasPrefix("find.") || key.hasSuffix(".find") || key == "tool_search" || key == "web_search":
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
        "find": String(localized: "Searching…"),
        "read": String(localized: "Reading…"),
        "suggest_todo": String(localized: "Drafting a to-do…"),
        "suggest_memory": String(localized: "Drafting a memory…"),
        "apple_notes": String(localized: "Opening Notes…"),
        "apple_calendar": String(localized: "Opening Calendar…"),
        "roci_settings": String(localized: "Opening settings…"),
        "show": String(localized: "Preparing a view…"),
        "generate_image": String(localized: "Making an image…"),
        "generate_audio": String(localized: "Making audio…"),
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
        activity.key == "mcp" ? mcpSymbol : symbols[name] ?? "globe"
    }

    private static let symbols = [
        "find": "magnifyingglass", "read": "doc.text", "suggest_todo": "checklist", "suggest_memory": "brain",
        "show": "chart.bar", "generate_image": "photo", "generate_audio": "waveform",
        "roci_settings": "gearshape", "tool_search": "wrench.and.screwdriver",
        "apple_notes": AppleApp.notes.symbol, "apple_calendar": AppleApp.calendar.symbol,
    ]

    /// A subject in quotes, cut to a title's length.
    private static func quoted(_ text: String) -> String {
        let short = text.count > titleSubjectLimit ? String(text.prefix(titleSubjectLimit - 1)) + "…" : text
        return "“\(short)”"
    }

    private static let titleSubjectLimit = 60

    private static func readable(_ name: String) -> String {
        name.replacingOccurrences(of: "_", with: " ")
    }
}
