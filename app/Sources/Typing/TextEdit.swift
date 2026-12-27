/// What changes before the cursor: how many characters go, then what is typed.
public struct TextEdit: Equatable, Sendable {
    public let deleting: Int
    public let typing: String

    public init(deleting: Int = 0, typing: String = "") {
        self.deleting = deleting
        self.typing = typing
    }

    /// Turns `old`, which ends at the cursor, into `new`: the start they share stays.
    init(from old: String, to new: String) {
        let same = zip(old, new).prefix { $0 == $1 }.count
        self.init(deleting: old.count - same, typing: String(new.dropFirst(same)))
    }
}
