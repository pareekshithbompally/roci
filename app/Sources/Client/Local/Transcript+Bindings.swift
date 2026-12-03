import Bindings
import Foundation

extension Transcript {
    init(_ value: Bindings.TranscriptRow) {
        self.init(
            text: value.text,
            language: value.language,
            model: value.model,
            segments: value.segments,
            createdAt: Date(unixMs: value.createdAt)
        )
    }
}
