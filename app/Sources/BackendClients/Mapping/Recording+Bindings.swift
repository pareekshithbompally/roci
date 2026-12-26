import Bindings
import Client
import Foundation

extension Recording {
    init(_ value: Bindings.RecordingRow) {
        self.init(
            id: value.id,
            filename: value.filename,
            path: value.path,
            durationSeconds: value.durationSeconds,
            createdAt: Date(unixMs: value.createdAt)
        )
    }
}
