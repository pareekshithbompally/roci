import Foundation
import Observation

/// Saves something edited here once changes pause, one save at a time (written notes, a marked-up PDF).
@Observable @MainActor
final class PendingSave {
    /// Why the last save failed, until one succeeds.
    private(set) var failure: String?
    @ObservationIgnored private let pause: TypingPause
    @ObservationIgnored private var chain: Task<Void, Never>?
    @ObservationIgnored private let failureNote: String
    /// Set by the owner once it is whole; saves nothing when there is nothing to save.
    @ObservationIgnored var write: @MainActor () async throws -> Void = {}

    /// `after`: how long changes pause first; `failureNote`: what a failed save says.
    init(after length: Duration, failureNote: String) {
        pause = TypingPause(length)
        self.failureNote = failureNote
    }

    /// Something changed; it saves once changes pause.
    func schedule() {
        pause.restart { [weak self] in await self?.flush() }
    }

    /// Saves now, after any save on its way.
    func flush() async {
        pause.cancel()
        let previous = chain
        let save = Task {
            await previous?.value
            await self.save()
        }
        chain = save
        await save.value
    }

    /// What was to be saved is going: nothing more is saved, and a save on its way has ended.
    func cancel() async {
        pause.cancel()
        await chain?.value
    }

    private func save() async {
        do {
            try await write()
            failure = nil
        } catch {
            failure = failureNote
        }
    }
}
