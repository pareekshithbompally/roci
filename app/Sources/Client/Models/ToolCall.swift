import Foundation

/// One tool call in a reply: what was asked, where it stands, and what came back.
public struct ToolCall: Sendable, Hashable, Identifiable {
    public enum State: Sendable, Hashable {
        case running, done, failed, stopped
    }

    public var id: String
    public var name: String
    /// The call's arguments as JSON text.
    public var inputJson: String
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

    public init(id: String, name: String, inputJson: String, state: State = .running, output: Output? = nil) {
        self.id = id
        self.name = name
        self.inputJson = inputJson
        self.state = state
        self.output = output
    }

    public var isRunning: Bool { state == .running }

    /// The call's arguments, decoded.
    public var input: [String: Any] {
        (try? JSONSerialization.jsonObject(with: Data(inputJson.utf8))) as? [String: Any] ?? [:]
    }
}
