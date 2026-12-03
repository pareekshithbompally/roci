import Foundation

/// Each running request's stop, by the backend's request id. A cancel can arrive before its request starts: it is
/// remembered, and that request stops as soon as it begins.
final class RunningRequests<ID: Hashable & Sendable>: @unchecked Sendable {
    private let lock = NSLock()
    private var running: [ID: @Sendable () -> Void] = [:]
    private var cancelled: Set<ID> = []

    /// Registers `stop` for `id`; false when `id` was cancelled already.
    func begin(_ id: ID, stop: @escaping @Sendable () -> Void) -> Bool {
        lock.withLock {
            guard cancelled.remove(id) == nil else { return false }
            running[id] = stop
            return true
        }
    }

    func end(_ id: ID) {
        lock.withLock { _ = running.removeValue(forKey: id) }
    }

    func cancel(_ id: ID) {
        let stop = lock.withLock { () -> (@Sendable () -> Void)? in
            guard let stop = running.removeValue(forKey: id) else {
                cancelled.insert(id)
                return nil
            }
            return stop
        }
        stop?()
    }
}
