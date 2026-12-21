import Foundation

/// One tool call in a reply: what was asked, where it stands, and what came back.
public struct ToolCall: Sendable, Hashable, Identifiable {
    public enum State: Sendable, Hashable {
        case running, done, failed, stopped
    }

    public var id: String
    public var name: String
    /// What it did and on what, as Rust read it, for its title.
    public var activity: Activity
    /// Its arguments, each as text.
    public var arguments: [Argument]
    public var state: State
    /// What it returned: nil while it runs and when it was stopped.
    public var output: Output?

    public struct Output: Sendable, Hashable {
        /// What the model read (the failure's text for a failed call).
        public var content: String
        public var meta: ToolResultMeta?

        public init(content: String, meta: ToolResultMeta? = nil) {
            self.content = content
            self.meta = meta
        }
    }

    /// What a call did (`roci_knowledge.find.meetings`, `web_search`, `mcp`, …) and on what: a query, title, site, limit or server.
    public struct Activity: Sendable, Hashable {
        public var key: String
        public var subject: String?

        public init(key: String, subject: String? = nil) {
            self.key = key
            self.subject = subject
        }
    }

    public struct Argument: Sendable, Hashable {
        public var name: String
        public var value: String

        public init(name: String, value: String) {
            self.name = name
            self.value = value
        }
    }

    public init(
        id: String, name: String, activity: Activity? = nil, arguments: [Argument] = [], state: State = .running,
        output: Output? = nil
    ) {
        self.id = id
        self.name = name
        self.activity = activity ?? Activity(key: name)
        self.arguments = arguments
        self.state = state
        self.output = output
    }

    public var isRunning: Bool { state == .running }
}
