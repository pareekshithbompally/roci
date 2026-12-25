import Foundation

/// A word read from a scanned page's picture: the line it is on, from 0, and its box in the page's points.
public struct PageWord: Sendable, Equatable {
    public var text: String
    public var line: Int
    public var box: CGRect

    public init(text: String, line: Int, box: CGRect) {
        self.text = text
        self.line = line
        self.box = box
    }
}
