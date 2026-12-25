import Bindings
import Client
import Foundation

extension Turn {
    init(_ value: Bindings.Turn) {
        self.init(
            speaker: value.speaker, startMs: Int(value.startMs), text: value.text,
            pauseBeforeMs: value.pauseBeforeMs.map { Int($0) }, chapter: value.chapter.map { Int($0) },
            lines: value.lines.map(TurnLine.init))
    }
}

extension TurnLine {
    init(_ value: Bindings.TurnLine) {
        self.init(startMs: Int(value.startMs), range: TextRange(value.range))
    }
}
