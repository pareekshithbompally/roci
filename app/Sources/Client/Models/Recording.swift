import Foundation

public struct Recording: Sendable, Hashable, Identifiable {
    public var id: String
    public var filename: String
    /// Where it is kept, under the app's data folder (`BackendClient.fileURL(path:)`).
    public var path: String
    public var durationSeconds: Double?
    public var createdAt: Date

    public init(
        id: String,
        filename: String,
        path: String = "",
        durationSeconds: Double? = nil,
        createdAt: Date
    ) {
        self.id = id
        self.filename = filename
        self.path = path
        self.durationSeconds = durationSeconds
        self.createdAt = createdAt
    }
}
