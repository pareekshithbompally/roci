import Foundation

/// One page of dictations and the opaque cursor of the next (nil at the end).
public struct DictationPage: Sendable, Hashable {
    public var items: [Dictation]
    public var next: String?

    public init(
        items: [Dictation],
        next: String?
    ) {
        self.items = items
        self.next = next
    }
}
