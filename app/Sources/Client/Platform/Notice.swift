public struct Notice: Sendable, Hashable, Identifiable {
    public var id: String
    public var title: String
    public var body: String
    public var category: String?
    public var userInfo: [String: String]
    /// The setting kind that mutes it.
    public var kind: String?
    /// Not shown while the app is in front (news of the app's own work).
    public var quietInFront: Bool

    public init(
        id: String, title: String, body: String, category: String? = nil, userInfo: [String: String] = [:],
        kind: String? = nil, quietInFront: Bool = false
    ) {
        self.id = id
        self.title = title
        self.body = body
        self.category = category
        self.userInfo = userInfo
        self.kind = kind
        self.quietInFront = quietInFront
    }
}
