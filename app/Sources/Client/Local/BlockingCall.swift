import Foundation

/// Runs async platform work for a synchronous callback from the backend, blocking the backend's thread until it ends.
/// The work runs detached, never on the main actor, and the caller is never the main thread (`CallbackThread`), so the
/// wait can't deadlock the UI.
enum BlockingCall {
    private final class Slot<T: Sendable>: @unchecked Sendable {
        var result: Result<T, any Error>?
        let done = DispatchSemaphore(value: 0)
    }

    static func run<T: Sendable>(_ work: @escaping @Sendable () async throws -> T) throws -> T {
        if let problem = CallbackThread.assertOffMain() { throw problem }
        let slot = Slot<T>()
        Task.detached {
            do {
                slot.result = .success(try await work())
            } catch {
                slot.result = .failure(error)
            }
            slot.done.signal()
        }
        slot.done.wait()
        guard let result = slot.result else { throw PlatformFailure.failed("no result") }
        return try result.get()
    }
}
