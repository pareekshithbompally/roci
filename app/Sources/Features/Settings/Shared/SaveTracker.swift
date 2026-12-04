import Client
import Observation

/// Runs a pane's writes and keeps the sentence for the last failure, which the pane shows in place, under its header
/// or the section it belongs to (docs/design-system.md §7); the next success clears it. Every settings view model
/// saves through one.
@Observable @MainActor
public final class SaveTracker {
    public private(set) var failure: String?

    public init() {}

    /// Runs `work`; a failure shows as `message`, or as the backend's own sentence when there is none.
    /// Returns whether it succeeded.
    @discardableResult
    public func run(failing message: String? = nil, _ work: () async throws -> Void) async -> Bool {
        do {
            try await work()
            failure = nil
            return true
        } catch let error as ClientError {
            failure = message ?? error.text
        } catch {
            failure = message ?? error.localizedDescription
        }
        return false
    }

    public func clear() {
        failure = nil
    }
}
