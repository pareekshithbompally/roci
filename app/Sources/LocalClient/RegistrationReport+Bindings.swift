import Bindings
import Client
import Foundation

extension RegistrationReport {
    init(_ value: Bindings.RegistrationReport) {
        self.init(
            status: CodingAgent(value.status),
            backups: value.backups,
            commandsRun: value.commandsRun
        )
    }
}
