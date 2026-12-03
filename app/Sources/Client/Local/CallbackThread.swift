import Foundation

/// The rule that keeps the backend's callbacks deadlock-free (ADR 0020): the backend calls them on its own threads,
/// never the main thread, and the adapters never hop to the main actor while the caller waits.
///
/// Two halves keep it: the ffi runs every async API method on its tokio runtime, and `LocalClient` makes every call
/// from off the main thread (its methods are `@concurrent`). A callback on the main thread is a bug: debug builds stop
/// on it; release builds refuse the call rather than block the main thread.
enum CallbackThread {
    /// Nil when the caller may block; the failure to throw otherwise.
    static func problem(isMainThread: Bool) -> PlatformFailure? {
        isMainThread ? .failed("a backend callback ran on the main thread") : nil
    }

    /// Stops a debug build when a callback runs on the main thread; returns the failure in a release build.
    @discardableResult
    static func assertOffMain(_ function: StaticString = #function) -> PlatformFailure? {
        guard let problem = problem(isMainThread: Thread.isMainThread) else { return nil }
        assertionFailure("backend callback \(function) ran on the main thread")
        return problem
    }
}
