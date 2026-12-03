import Bindings
import Foundation

extension Note {
    init(_ value: Bindings.NoteRow) {
        self.init(
            id: value.id,
            text: value.text,
            createdAt: Date(unixMs: value.createdAt),
            updatedAt: Date(unixMs: value.updatedAt)
        )
    }
}
