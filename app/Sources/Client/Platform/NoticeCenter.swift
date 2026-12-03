import Foundation

/// Local notifications (UserNotifications). Answers go back through `BackendClient.answerNotification`. Throws
/// `PlatformFailure`.
public protocol NoticeCenter: AnyObject, Sendable {
    func status() async throws -> NotificationStatus
    /// The status after asking; `error` when the system refused to ask.
    func requestPermission() async throws -> (status: NotificationStatus, error: String?)
    func setCategories(_ categories: [NoticeCategory]) async throws
    /// Shows `notice` now, or at `at`. Posting an id again replaces the earlier one.
    func show(_ notice: Notice, at: Date?) async throws
    func remove(ids: [String]) async throws
    func removePending(prefix: String) async throws
}
