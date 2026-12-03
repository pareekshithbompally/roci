import Bindings
import Foundation

extension Asset {
    init(_ value: Bindings.AssetRow) {
        self.init(
            id: value.id,
            kind: value.kind,
            path: value.path,
            previewPath: value.previewPath,
            meetingId: value.meetingId,
            chatId: value.chatId,
            durationSeconds: value.durationSeconds,
            meta: value.meta,
            createdAt: Date(unixMs: value.createdAt)
        )
    }
}
