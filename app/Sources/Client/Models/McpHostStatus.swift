import Foundation

public struct McpHostStatus: Sendable, Hashable {
    public var listening: Bool
    public var clients: Int
    public var agents: [ConnectedAgent]
    public var error: String?

    public init(
        listening: Bool,
        clients: Int,
        agents: [ConnectedAgent],
        error: String? = nil
    ) {
        self.listening = listening
        self.clients = clients
        self.agents = agents
        self.error = error
    }
}
