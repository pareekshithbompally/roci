/// An integration's switch (`calendarIntegration`, `spotlightIntegration`, …), with the fields some carry.
public struct IntegrationSetting: Codable, Sendable, Hashable {
    public var enabled: Bool
    /// Apple Notes: Unix ms it was turned on; meetings from before aren't sent.
    public var since: Int64?
    /// Reminders: the EventKit list synced with.
    public var listId: String?

    public init(enabled: Bool, since: Int64? = nil, listId: String? = nil) {
        self.enabled = enabled
        self.since = since
        self.listId = listId
    }
}
