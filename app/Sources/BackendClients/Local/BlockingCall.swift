#if os(macOS)
    import Client
    import Foundation

    /// Runs async platform work for a synchronous callback from the backend, blocking the backend's thread until it ends.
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
#endif
