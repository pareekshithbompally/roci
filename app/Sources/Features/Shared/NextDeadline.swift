import Foundation

/// One wake at the next moment Rust named, each replacing the last: a screen reads again then, never on a clock.
@MainActor
final class NextDeadline {
    private var wake: Task<Void, Never>?

    /// Runs `action` at `at`, dropping the wake before it; none when `at` is nil.
    func schedule(_ at: Date?, _ action: @escaping @MainActor () async -> Void) {
        cancel()
        guard let at else { return }
        wake = Task {
            try? await Task.sleep(for: .seconds(max(at.timeIntervalSinceNow, 0)))
            guard !Task.isCancelled else { return }
            await action()
        }
    }

    func cancel() {
        wake?.cancel()
        wake = nil
    }
}
