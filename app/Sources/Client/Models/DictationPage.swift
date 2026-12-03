import Foundation

public struct DictationPage: Sendable, Hashable {
    public var items: [Dictation]
    public var total: Int

    public init(
        items: [Dictation],
        total: Int
    ) {
        self.items = items
        self.total = total
    }
}
