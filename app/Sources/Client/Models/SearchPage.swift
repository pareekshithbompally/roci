/// One page of search hits and the opaque cursor of the next (nil at the end).
public struct SearchPage: Sendable, Hashable {
    public var hits: [TextHit]
    public var next: String?

    public init(hits: [TextHit], next: String?) {
        self.hits = hits
        self.next = next
    }
}
