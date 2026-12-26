#if os(macOS)
    import Bindings
    import Client
    import Foundation

    /// `CalendarStore` as the backend's `CalendarSource` callback (ADR 0020).
    final class CalendarStoreAdapter: CalendarSource {
        private let store: any CalendarStore

        init(_ store: any CalendarStore) {
            self.store = store
        }

        func listEvents(startAt: Int64, endAt: Int64) throws -> [Bindings.CalendarEvent] {
            if CallbackThread.assertOffMain() != nil {
                throw PlatformError.Failed(message: "called on the main thread")
            }
            return try PlatformError.bridging {
                try store.events(start: Date(unixMs: startAt), end: Date(unixMs: endAt)).map(\.bindings)
            }
        }

        func requestAccess() throws -> Bool {
            if CallbackThread.assertOffMain() != nil {
                throw PlatformError.Failed(message: "called on the main thread")
            }
            let store = store
            return try PlatformError.bridging { try BlockingCall.run { await store.requestAccess() } }
        }

        func saveEvent(draft: Bindings.EventDraft) throws {
            if CallbackThread.assertOffMain() != nil {
                throw PlatformError.Failed(message: "called on the main thread")
            }
            try PlatformError.bridging { try store.save(EventDraft(draft)) }
        }
    }
#endif
