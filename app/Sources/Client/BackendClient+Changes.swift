import Foundation

extension BackendClient {
    /// One tick for each burst of the events `matters` picks: those that come while the last tick is still handled are one more.
    public func changes(_ matters: @escaping @Sendable (AppEvent) -> Bool) -> AsyncStream<Void> {
        let events = events()
        return AsyncStream(bufferingPolicy: .bufferingNewest(1)) { continuation in
            let forwarding = Task {
                for await event in events where matters(event) { continuation.yield() }
                continuation.finish()
            }
            continuation.onTermination = { _ in forwarding.cancel() }
        }
    }
}
