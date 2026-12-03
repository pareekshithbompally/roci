import Bindings
import Foundation

extension StorageUsage {
    init(_ value: Bindings.StorageUsage) {
        self.init(
            meetings: Int(value.meetings),
            chats: Int(value.chats),
            dictations: Int(value.dictations),
            assets: value.assets.map(AssetUsage.init),
            databaseBytes: Int(value.databaseBytes),
            cacheBytes: Int(value.cacheBytes),
            modelsBytes: Int(value.modelsBytes)
        )
    }
}
