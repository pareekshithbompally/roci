import Foundation

public struct ListedModel: Sendable, Hashable, Identifiable {
    public var id: String
    public var report: ModelReport
    public var loaded: Bool?

    public init(
        id: String,
        report: ModelReport,
        loaded: Bool? = nil
    ) {
        self.id = id
        self.report = report
        self.loaded = loaded
    }
}
