import Foundation

public struct McpHostStatus: Sendable, Hashable {
    public var listening: Bool
    public var clients: Int
    public var agents: [ConnectedAgent]
    public var error: String?
    /// The command another agent's MCP config runs to reach the app; nil without the app's path.
    public var launch: McpLaunch?

    public init(
        listening: Bool,
        clients: Int,
        agents: [ConnectedAgent],
        error: String? = nil,
        launch: McpLaunch? = nil
    ) {
        self.listening = listening
        self.clients = clients
        self.agents = agents
        self.error = error
        self.launch = launch
    }
}

/// How another agent's MCP config launches the app ("Other agents": the command and its arguments).
public struct McpLaunch: Sendable, Hashable {
    /// The server's name in the agent's config.
    public var name: String
    public var command: String
    public var args: [String]
    /// The command and its arguments as one line to paste into a shell (Rust quotes each part as needed).
    public var shellLine: String

    public init(name: String, command: String, args: [String], shellLine: String) {
        self.name = name
        self.command = command
        self.args = args
        self.shellLine = shellLine
    }
}
