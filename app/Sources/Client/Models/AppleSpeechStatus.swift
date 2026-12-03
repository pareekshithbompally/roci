import Foundation

public struct AppleSpeechStatus: Sendable, Hashable {
    public var available: Bool
    public var authorization: String
    public var installed: Bool
    public var languages: [String]

    public init(
        available: Bool,
        authorization: String,
        installed: Bool,
        languages: [String]
    ) {
        self.available = available
        self.authorization = authorization
        self.installed = installed
        self.languages = languages
    }
}
