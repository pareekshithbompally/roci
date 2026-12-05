import Client
import Observation

/// A pane's state: whether its data has arrived (until then it shows as placeholders, docs/design-system.md §6), and
/// the sentence for the last failed load or write, shown in place under its header or section (§7); the next success
/// clears it. Every settings view model loads and saves through one.
@Observable @MainActor
public final class SaveTracker {
    public private(set) var failure: String?
    /// The first load finished (or failed): the pane shows its content. Later loads refresh in place.
    public private(set) var isLoaded = false

    public init() {}

    /// Loads the pane's data; the first load ends its placeholders, whether it worked or not.
    public func load(_ work: () async throws -> Void) async {
        await run(work)
        isLoaded = true
    }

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

    /// Shows `failure` as the pane's last failure (a step that half-worked, such as servers that didn't start).
    public func report(_ failure: String) {
        self.failure = failure
    }

    public func clear() {
        failure = nil
    }
}
