import Bindings
import Client

extension AsyncStream where Element: Sendable {
    /// A Rust stream as a Swift one. Cancelling its task alone doesn't end a wait for the next value: `cancel` does.
    static func reading(
        keeping policy: Continuation.BufferingPolicy = .unbounded, cancel: @escaping @Sendable () -> Void,
        next: @escaping @Sendable () async -> Element?
    ) -> Self {
        AsyncStream(bufferingPolicy: policy) { continuation in
            let task = Task {
                while let value = await next() { continuation.yield(value) }
                continuation.finish()
            }
            continuation.onTermination = { _ in
                cancel()
                task.cancel()
            }
        }
    }
}

extension AsyncStream where Element == Client.DictationLevels {
    #if os(macOS)
        typealias Source = Bindings.DictationLevelsStream
    #else
        typealias Source = Bindings.DeviceLevelsStream
    #endif

    /// Newest only: a reader that falls behind gets the latest reading.
    static func reading(_ levels: Source) -> Self {
        reading(keeping: .bufferingNewest(1), cancel: { levels.cancel() }) {
            await levels.next().map(Client.DictationLevels.init)
        }
    }
}
