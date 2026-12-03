import Foundation

public struct StorageUsage: Sendable, Hashable {
    public var meetings: Int
    public var chats: Int
    public var dictations: Int
    public var assets: [AssetUsage]
    public var databaseBytes: Int
    public var cacheBytes: Int
    public var modelsBytes: Int

    public init(
        meetings: Int,
        chats: Int,
        dictations: Int,
        assets: [AssetUsage],
        databaseBytes: Int,
        cacheBytes: Int,
        modelsBytes: Int
    ) {
        self.meetings = meetings
        self.chats = chats
        self.dictations = dictations
        self.assets = assets
        self.databaseBytes = databaseBytes
        self.cacheBytes = cacheBytes
        self.modelsBytes = modelsBytes
    }
}
