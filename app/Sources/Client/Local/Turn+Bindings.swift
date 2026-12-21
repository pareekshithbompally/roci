import Bindings
import Foundation

extension Turn {
    init(_ value: Bindings.Turn) {
        self.init(
            speaker: value.speaker, startMs: Int(value.startMs), text: value.text,
            pauseBeforeMs: value.pauseBeforeMs.map { Int($0) }, chapter: value.chapter.map { Int($0) })
    }
}
