import Bindings
import Client
import Foundation

extension McpHostStatus {
    init(_ value: Bindings.HostStatus) {
        self.init(
            listening: value.listening,
            clients: Int(value.clients),
            agents: value.agents.map(ConnectedAgent.init),
            error: value.error,
            launch: value.launch.map {
                McpLaunch(name: $0.name, command: $0.command, args: $0.args, shellLine: $0.shellLine)
            }
        )
    }
}
