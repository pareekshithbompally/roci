import Foundation
import Observation
import UI

/// Text written ahead of Rust's copy (meeting notes, a Knowledge file), saved once writing pauses, one save at a time.
@Observable @MainActor
public final class PendingText {
    /// The text as written here.
    public private(set) var text: String
    /// Why the last save failed, until one succeeds.
    public private(set) var failure: String?
    private var saved: String
    @ObservationIgnored private var pause: Task<Void, Never>?
    @ObservationIgnored private var chain: Task<Void, Never>?
    @ObservationIgnored private let failureNote: String
    @ObservationIgnored private let write: @MainActor (String) async throws -> Void

    /// `text`: Rust's copy; `failureNote`: what a failed save says; `write`: one save to Rust.
    public init(
        _ text: String = "", failureNote: String, write: @escaping @MainActor (String) async throws -> Void
    ) {
        self.text = text
        saved = text
        self.failureNote = failureNote
        self.write = write
    }

    /// Whether text written here hasn't reached Rust yet.
    public var hasUnsaved: Bool { text != saved }

    /// Rust's copy, which may have changed elsewhere; taken only while no edit is on its way.
    public func received(_ text: String) {
        guard !hasUnsaved else { return }
        self.text = text
        saved = text
    }

    /// Takes an edit; it saves once writing pauses.
    public func edit(_ text: String) {
        self.text = text
        pause?.cancel()
        pause = Task {
            try? await Task.sleep(for: Motion.saveDebounce)
            if !Task.isCancelled { await flush() }
        }
    }

    /// Saves now if Rust doesn't have the text yet, after any save on its way.
    public func flush() async {
        pause?.cancel()
        let previous = chain
        let save = Task {
            await previous?.value
            await self.save()
        }
        chain = save
        await save.value
    }

    private func save() async {
        let text = text
        guard text != saved else { return }
        do {
            try await write(text)
            saved = text
            failure = nil
        } catch {
            failure = failureNote
        }
    }
}
