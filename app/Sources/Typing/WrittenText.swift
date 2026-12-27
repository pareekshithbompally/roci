/// The text before the cursor. Some apps tell a keyboard of a change late, or never tell it their text, so what was just
/// written there counts until they do.
public struct WrittenText: Sendable {
    /// What the app says of its text now.
    public struct Report: Sendable {
        public let before: String
        let after: String
        let hasText: Bool

        public init(before: String = "", after: String = "", hasText: Bool = false) {
            self.before = before
            self.after = after
            self.hasText = hasText
        }

        fileprivate var isEmpty: Bool { before.isEmpty && after.isEmpty }
    }

    /// How long an app may be behind.
    public static let patience = Duration.milliseconds(500)
    /// How many texts it may be behind.
    private static let longest = 32

    private var written = ""
    /// What the text was on its way to `written`: the app may still say so.
    private var passed: [String] = []
    private var last: ContinuousClock.Instant?
    /// The app has shown some of its text: when it shows none, there is none by the cursor.
    private var hasShown = false

    public init() {}

    public mutating func read(_ report: Report, at now: ContinuousClock.Instant) -> String {
        if !report.isEmpty { hasShown = true }
        guard let last else { return report.before }
        if report.hasText, report.isEmpty, !hasShown { return written }
        return now - last < Self.patience && passed.contains(report.before) ? written : report.before
    }

    /// `before`: the text as `read` gave it.
    public mutating func write(_ edit: TextEdit, over before: String, at now: ContinuousClock.Instant) {
        guard edit != TextEdit() else { return }
        if last.map({ now - $0 >= Self.patience }) ?? true { passed = [] }
        // Each deletion is a change of its own to the app.
        passed += (0...edit.deleting).map { String(before.dropLast($0)) }
        passed = passed.suffix(Self.longest)
        written = before.dropLast(edit.deleting) + edit.typing
        last = now
    }
}
