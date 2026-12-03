import Foundation

public struct RegistrationReport: Sendable, Hashable {
    public var status: CodingAgent
    public var backups: [String]
    public var commandsRun: [[String]]

    public init(
        status: CodingAgent,
        backups: [String],
        commandsRun: [[String]]
    ) {
        self.status = status
        self.backups = backups
        self.commandsRun = commandsRun
    }
}
