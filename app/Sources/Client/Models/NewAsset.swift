import Foundation

public struct NewAsset: Sendable, Hashable {
    public var kind: String
    public var path: String
    public var previewPath: String?
    public var durationSeconds: Double?
    public var meta: String?
    public var kept: Bool

    public init(
        kind: String,
        path: String,
        previewPath: String? = nil,
        durationSeconds: Double? = nil,
        meta: String? = nil,
        kept: Bool
    ) {
        self.kind = kind
        self.path = path
        self.previewPath = previewPath
        self.durationSeconds = durationSeconds
        self.meta = meta
        self.kept = kept
    }
}
