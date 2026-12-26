import Bindings
import Client
import Foundation

extension CodingAgent {
    init(_ value: Bindings.AgentStatus) {
        self.init(
            id: CodingAgentKind(value.id),
            installed: value.installed,
            registration: Registration(value.registration),
            configPath: value.configPath,
            problem: value.problem,
            available: value.available
        )
    }
}
