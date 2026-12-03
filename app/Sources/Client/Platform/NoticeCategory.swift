/// A notification's buttons, by category id.
public struct NoticeCategory: Sendable, Hashable, Identifiable {
    public struct Action: Sendable, Hashable, Identifiable {
        public var id: String
        public var title: String

        public init(id: String, title: String) {
            self.id = id
            self.title = title
        }
    }

    public var id: String
    public var actions: [Action]

    public init(id: String, actions: [Action]) {
        self.id = id
        self.actions = actions
    }
}
