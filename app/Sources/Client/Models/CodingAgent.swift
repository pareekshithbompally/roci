import Foundation

public struct CodingAgent: Sendable, Hashable {
    public var id: CodingAgentKind
    public var installed: Bool
    public var registration: Registration
    public var configPath: String
    public var problem: String?
    /// The app can be added to it (Rust: installed, its config readable).
    public var available: Bool

    public init(
        id: CodingAgentKind,
        installed: Bool,
        registration: Registration,
        configPath: String,
        problem: String? = nil,
        available: Bool = false
    ) {
        self.id = id
        self.installed = installed
        self.registration = registration
        self.configPath = configPath
        self.problem = problem
        self.available = available
    }
}
