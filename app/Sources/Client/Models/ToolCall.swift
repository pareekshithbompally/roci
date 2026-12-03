import Foundation

/// One tool call in a reply: what was asked, and once it ran, what came back.
public struct ToolCall: Sendable, Hashable, Identifiable {
    public var id: String
    public var name: String
    /// The call's arguments as JSON text.
    public var inputJson: String
    /// Nil while it runs.
    public var output: Output?

    public struct Output: Sendable, Hashable {
        /// What the model read.
        public var content: String
        public var isError: Bool
        public var meta: ToolResultMeta?

        public init(content: String, isError: Bool, meta: ToolResultMeta?) {
            self.content = content
            self.isError = isError
            self.meta = meta
        }
    }

    public init(id: String, name: String, inputJson: String, output: Output? = nil) {
        self.id = id
        self.name = name
        self.inputJson = inputJson
        self.output = output
    }

    public var isRunning: Bool { output == nil }

    /// The call's arguments, decoded.
    public var input: [String: Any] {
        (try? JSONSerialization.jsonObject(with: Data(inputJson.utf8))) as? [String: Any] ?? [:]
    }
}
