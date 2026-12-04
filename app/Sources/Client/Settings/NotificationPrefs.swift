/// Which notifications Roci sends (Settings › Notifications), as the old app stored them: every kind on, meeting
/// reminders two minutes before.
public struct NotificationPrefs: StoredSetting {
    public static let key = SettingKey.notifications
    public static let defaults = NotificationPrefs()

    public var meetingReminders = true
    public var meetingLeadMinutes = 2
    public var detectedCalls = true
    public var recordingReady = true
    public var hexImports = true
    public var modelDownloads = true
    public var chatReplies = true
    public var todoReminders = true

    public init() {}

    public init(from decoder: any Decoder) throws {
        let values = try decoder.container(keyedBy: CodingKeys.self)
        let defaults = Self.defaults
        meetingReminders = values.value(.meetingReminders, or: defaults.meetingReminders)
        meetingLeadMinutes = values.value(.meetingLeadMinutes, or: defaults.meetingLeadMinutes)
        detectedCalls = values.value(.detectedCalls, or: defaults.detectedCalls)
        recordingReady = values.value(.recordingReady, or: defaults.recordingReady)
        hexImports = values.value(.hexImports, or: defaults.hexImports)
        modelDownloads = values.value(.modelDownloads, or: defaults.modelDownloads)
        chatReplies = values.value(.chatReplies, or: defaults.chatReplies)
        todoReminders = values.value(.todoReminders, or: defaults.todoReminders)
    }
}
