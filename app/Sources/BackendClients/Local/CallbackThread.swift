#if os(macOS)
    import Client
    import Foundation

    /// The backend calls callbacks on its own threads, never the main thread, so they can't deadlock (ADR 0020).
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
#endif
