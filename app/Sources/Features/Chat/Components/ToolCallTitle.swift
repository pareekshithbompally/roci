import Client
import Foundation

/// A tool call's title: a verb and what it worked on for built-in tools ("Searched meetings for “budget”"),
/// `server · tool` for MCP tools (named `server/tool`), "failed" on error, and "skipped" for a call the turn's budget
/// refused (a repeat, or past the call limit).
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
        "find.knowledge": ("Searching knowledge", "Searched knowledge"),
        "find.knowledge.list": ("Reading knowledge", "Read knowledge"),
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
        "show.chart": ("Drawing chart", "Drew chart"),
        "show.stats": ("Laying out figures", "Showed figures"),
        "show.table": ("Building table", "Showed table"),
        "generate_image": ("Making image", "Made image"),
        "tool_search": ("Finding tools", "Found tools"),
        "webSearch": ("Searching the web", "Searched the web"),
        "web_search": ("Searching the web", "Searched the web"),
        "googleSearch": ("Searching the web", "Searched the web"),
        "browserSearch": ("Searching the web", "Searched the web"),
    ]

    private static let modeArgument = [
        "find": "in", "suggest_todo": "action", "suggest_memory": "action", "show": "kind",
    ]

    /// A call the model is still writing: what it is about to do, from its tool alone (its arguments aren't in yet).
    static func preparing(_ name: String) -> String {
        if let server = server(name: name) { return "\(server) · \(readable(tool(of: name)))…" }
        return preparingLabels[name] ?? String(localized: "Preparing \(readable(name))…")
    }

    /// What each built-in tool is about to do, before its arguments say which way.
    private static let preparingLabels: [String: String] = [
        "find": String(localized: "Searching…"),
        "read": String(localized: "Reading…"),
        "suggest_todo": String(localized: "Drafting a to-do…"),
        "suggest_memory": String(localized: "Drafting a memory…"),
        "show": String(localized: "Preparing a view…"),
        "generate_image": String(localized: "Making an image…"),
        "tool_search": String(localized: "Finding tools…"),
        "webSearch": String(localized: "Searching the web…"),
        "web_search": String(localized: "Searching the web…"),
        "googleSearch": String(localized: "Searching the web…"),
        "browserSearch": String(localized: "Searching the web…"),
    ]

    /// The MCP server that ran it; nil for a built-in tool.
    static func server(of call: ToolCall) -> String? {
        server(name: call.name)
    }

    /// The tool part of an MCP tool's `server/tool` name.
    private static func tool(of name: String) -> String {
        String(name.drop { $0 != "/" }.dropFirst())
    }

    /// The MCP server a tool named `server/tool` belongs to; nil for a built-in tool.
    private static func server(name: String) -> String? {
        name.contains("/") ? String(name.prefix { $0 != "/" }) : nil
    }

    static func title(of call: ToolCall) -> String {
        let input = call.input
        if let server = server(of: call) {
            let tool = readable(tool(of: call.name))
            if call.state == .failed { return "\(server) · \(tool) failed" }
            return "\(server) · \(tool)" + (call.isRunning ? "…" : "")
        }
        let key = key(of: call, input: input)
        guard let label = labels[key] else {
            if call.state == .failed { return "\(readable(call.name)) failed" }
            return call.isRunning ? "Running \(readable(call.name))…" : "Used \(readable(call.name))"
        }
        if call.state == .failed { return "\(label.running) failed" }
        if call.output?.meta?.skipped == true { return "\(label.running) skipped" }
        let verb = call.isRunning ? label.running : label.done
        let title = detail(key: key, call: call, input: input).map { "\(verb) \($0)" } ?? verb
        return title + (call.isRunning ? "…" : "")
    }

    /// The call's symbol: an MCP server's tool, else what the built-in tool does.
    static func symbol(of call: ToolCall) -> String {
        symbol(name: call.name)
    }

    /// The symbol for a tool named `name`.
    static func symbol(name: String) -> String {
        if server(name: name) != nil { return "puzzlepiece.extension" }
        return symbols[name] ?? "globe"
    }

    private static let symbols = [
        "find": "magnifyingglass", "read": "doc.text", "suggest_todo": "checklist", "suggest_memory": "brain",
        "show": "chart.bar", "generate_image": "photo",
    ]

    /// "850ms" or "1.2s".
    static func duration(_ ms: Int) -> String {
        ms < 1000 ? "\(ms)ms" : String(format: "%.1fs", Double(ms) / 1000)
    }

    private static func key(of call: ToolCall, input: [String: Any]) -> String {
        if call.name == "read" {
            if input["chat_id"] != nil { return "read.chat" }
            if input["entity_id"] != nil { return "read.entity" }
            if input["document_id"] != nil { return "read.document" }
            return "read.meeting"
        }
        guard let mode = modeArgument[call.name], let value = input[mode] else { return call.name }
        let listing = call.name == "find" && (input["query"] as? String)?.isEmpty != false ? ".list" : ""
        return "\(call.name).\(value)\(listing)"
    }

    private static func detail(key: String, call: ToolCall, input: [String: Any]) -> String? {
        switch key {
        case "find.meetings", "find.chats", "find.todos", "find.memories", "find.knowledge", "find.documents",
            "tool_search", "webSearch", "web_search", "googleSearch", "browserSearch":
            if let query = quoted(input["query"]) { return "for \(query)" }
            if let url = input["url"] as? String, let host = URL(string: url)?.host() { return "on \(host)" }
            return nil
        case "read.meeting":
            return quoted(header("## Meeting: ", in: call.output?.content) ?? input["meeting_id"])
        case "read.document":
            return quoted(header("## Document: ", in: call.output?.content))
        case "find.meetings.list": return (input["limit"] as? Int).map { "(up to \($0) meetings)" }
        case "find.chats.list": return (input["limit"] as? Int).map { "(up to \($0) chats)" }
        case "suggest_todo.add", "suggest_todo.update", "suggest_memory.save": return quoted(input["text"])
        case "show.chart", "show.stats", "show.table": return quoted(input["title"])
        default: return nil
        }
    }

    private static func header(_ prefix: String, in content: String?) -> String? {
        guard let line = content?.split(separator: "\n").first(where: { $0.hasPrefix(prefix) }) else { return nil }
        let title = line.dropFirst(prefix.count)
        return String(title.components(separatedBy: " — ").first ?? String(title))
    }

    private static func quoted(_ value: Any?) -> String? {
        guard let text = (value as? String)?.trimmingCharacters(in: .whitespacesAndNewlines), !text.isEmpty else {
            return nil
        }
        let short = text.count > 60 ? String(text.prefix(59)) + "…" : text
        return "“\(short)”"
    }

    private static func readable(_ name: String) -> String {
        name.replacingOccurrences(of: "_", with: " ")
    }
}
