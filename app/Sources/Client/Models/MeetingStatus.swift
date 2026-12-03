import Foundation

public struct MeetingStatus: Sendable, Hashable {
    public var status: String
    public var failedStep: String?
    public var error: String?

    public init(
        status: String,
        failedStep: String? = nil,
        error: String? = nil
    ) {
        self.status = status
        self.failedStep = failedStep
        self.error = error
    }
}
