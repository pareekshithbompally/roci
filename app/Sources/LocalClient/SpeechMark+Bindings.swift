import Bindings
import Client
import Foundation

extension SpeechMark {
    init(_ value: Bindings.SpeechMark) {
        self.init(
            text: value.text, offset: Int(value.offset), atMs: value.atMs,
            unit: value.unit == .word ? .word : .sentence, native: value.native)
    }
}
