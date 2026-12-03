public struct Notice: Sendable, Hashable, Identifiable {
    public var id: String
    public var title: String
    public var body: String
    public var category: String?
    public var userInfo: [String: String]
    /// The setting kind that mutes it.
    public var kind: String?

    public init(
        id: String, title: String, body: String, category: String? = nil, userInfo: [String: String] = [:],
        kind: String? = nil
    ) {
        self.id = id
        self.title = title
        self.body = body
        self.category = category
        self.userInfo = userInfo
        self.kind = kind
    }
}
