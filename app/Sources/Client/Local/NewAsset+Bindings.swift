import Bindings
import Foundation

extension NewAsset {
    init(_ value: Bindings.NewAsset) {
        self.init(
            kind: value.kind,
            path: value.path,
            previewPath: value.previewPath,
            durationSeconds: value.durationSeconds,
            meta: value.meta,
            kept: value.kept
        )
    }

    var bindings: Bindings.NewAsset {
        Bindings.NewAsset(
            kind: kind,
            path: path,
            previewPath: previewPath,
            durationSeconds: durationSeconds,
            meta: meta,
            kept: kept
        )
    }
}
