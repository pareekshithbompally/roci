import Foundation

public struct CodingAgent: Sendable, Hashable {
    public var id: CodingAgentKind
    public var installed: Bool
    public var registration: Registration
    public var configPath: String
    public var problem: String?

    public init(
        id: CodingAgentKind,
        installed: Bool,
        registration: Registration,
        configPath: String,
        problem: String? = nil
    ) {
        self.id = id
        self.installed = installed
        self.registration = registration
        self.configPath = configPath
        self.problem = problem
    }
}
