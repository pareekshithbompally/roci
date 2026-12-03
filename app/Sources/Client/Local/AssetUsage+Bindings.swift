import Bindings
import Foundation

extension AssetUsage {
    init(_ value: Bindings.KindUsage) {
        self.init(
            kind: value.kind,
            count: Int(value.count),
            bytes: Int(value.bytes)
        )
    }
}
