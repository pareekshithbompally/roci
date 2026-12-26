#if os(macOS)
    import Bindings
    import Client
    import Foundation

    /// `NoticeCenter` as the backend's `Notifier` callback (ADR 0020).
    final class NoticeCenterAdapter: Notifier {
        private let center: any NoticeCenter

        init(_ center: any NoticeCenter) {
            self.center = center
        }

        func getStatus() throws -> Bindings.NotificationStatus {
            if CallbackThread.assertOffMain() != nil {
                throw PlatformError.Failed(message: "called on the main thread")
            }
            let center = center
            return try PlatformError.bridging { try BlockingCall.run { try await center.status().bindings } }
        }

        func requestPermission() throws -> PermissionAnswer {
            if CallbackThread.assertOffMain() != nil {
                throw PlatformError.Failed(message: "called on the main thread")
            }
            let center = center
            return try PlatformError.bridging {
                try BlockingCall.run {
                    let answer = try await center.requestPermission()
                    return PermissionAnswer(status: answer.status.bindings, error: answer.error)
                }
            }
        }

        func setCategories(categories: [NotificationCategory]) throws {
            if CallbackThread.assertOffMain() != nil {
                throw PlatformError.Failed(message: "called on the main thread")
            }
            let center = center
            let mapped = categories.map { category in
                NoticeCategory(
                    id: category.id, actions: category.actions.map { NoticeCategory.Action(id: $0.id, title: $0.title) }
                )
            }
            try PlatformError.bridging { try BlockingCall.run { try await center.setCategories(mapped) } }
        }

        func showNotice(notice: Bindings.Notice, atMs: Int64?) throws {
            if CallbackThread.assertOffMain() != nil {
                throw PlatformError.Failed(message: "called on the main thread")
            }
            let center = center
            let mapped = Notice(
                id: notice.id, title: notice.title, body: notice.body, category: notice.category,
                userInfo: notice.userInfo, kind: notice.kind, quietInFront: notice.quietInFront)
            let at = atMs.map { Date(unixMs: $0) }
            try PlatformError.bridging { try BlockingCall.run { try await center.show(mapped, at: at) } }
        }

        func removeNotices(ids: [String]) throws {
            if CallbackThread.assertOffMain() != nil {
                throw PlatformError.Failed(message: "called on the main thread")
            }
            let center = center
            try PlatformError.bridging { try BlockingCall.run { try await center.remove(ids: ids) } }
        }

        func removePendingWithPrefix(prefix: String) throws {
            if CallbackThread.assertOffMain() != nil {
                throw PlatformError.Failed(message: "called on the main thread")
            }
            let center = center
            try PlatformError.bridging { try BlockingCall.run { try await center.removePending(prefix: prefix) } }
        }
    }
#endif
