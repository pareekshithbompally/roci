import Foundation
import Observation
import UI

/// Text written ahead of Rust's copy (meeting notes, a Knowledge file), saved once writing pauses, one save at a time.
@Observable @MainActor
public final class PendingText {
    /// The text as written here.
    public private(set) var text: String
    /// Why the last save failed, until one succeeds.
    public var failure: String? { saving.failure }
    private var saved: String
    private let saving: PendingSave

    /// `text`: Rust's copy; `failureNote`: what a failed save says; `write`: one save to Rust.
    public init(
        _ text: String = "", failureNote: String, write: @escaping @MainActor (String) async throws -> Void
    ) {
        self.text = text
        saved = text
        saving = PendingSave(after: Motion.saveDebounce, failureNote: failureNote)
        saving.write = { [weak self] in
            guard let self, hasUnsaved else { return }
            let text = self.text
            try await write(text)
            saved = text
        }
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
        saving.schedule()
    }

    /// Saves now if Rust doesn't have the text yet, after any save on its way.
    public func flush() async { await saving.flush() }
}
