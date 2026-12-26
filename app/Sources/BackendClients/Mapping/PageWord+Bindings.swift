import Bindings
import Client
import Foundation

extension PageWord {
    init(_ word: Bindings.PageWord) {
        self.init(
            text: word.text, line: Int(word.line),
            box: CGRect(x: word.x, y: word.y, width: word.width, height: word.height))
    }
}

extension Bindings.PageWord {
    init(_ word: PageWord) {
        self.init(
            text: word.text, line: UInt32(word.line), x: word.box.minX, y: word.box.minY, width: word.box.width,
            height: word.box.height)
    }
}
