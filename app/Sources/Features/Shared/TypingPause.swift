import SwiftUI
import UI

/// One action once typing settles, each edit putting it off again: how every search field and written text waits.
@MainActor
final class TypingPause {
    /// The wait under way with its action, for a test to follow.
    private(set) var task: Task<Void, Never>?
    private let length: Duration

    init(_ length: Duration = Motion.searchDebounce) {
        self.length = length
    }

    /// Runs `action` after the pause, dropping the one before it.
    func restart(_ action: @escaping @MainActor () async -> Void) {
        cancel()
        task = Task { [length] in
            try? await Task.sleep(for: length)
            if !Task.isCancelled { await action() }
        }
    }

    func cancel() {
        task?.cancel()
        task = nil
    }
}

extension View {
    /// Runs `action` when the view appears and each time typing in `text` settles; `waits` false runs it at once.
    func onTypingPause(
        in text: some Equatable & Sendable, waits: Bool = true, _ action: @escaping @MainActor () async -> Void
    ) -> some View {
        task(id: text) {
            if waits { try? await Task.sleep(for: Motion.searchDebounce) }
            if !Task.isCancelled { await action() }
        }
    }
}
