import Client
import Observation

/// The live work the sidebar's activity button and popover show; Rust keeps the list, this reads it on each change.
@Observable @MainActor
public final class ActivityModel {
    public private(set) var view = ActivityView()
    /// A failure from a row's button (a download that wouldn't start again).
    public var notice: ClientError?
    private let client: any BackendClient

    public init(client: any BackendClient) {
        self.client = client
    }

    public var items: [ActivityItem] { view.items }
    public var summary: ActivitySummary { view.summary }
    public var canClear: Bool { view.items.contains { $0.status.isSettled } }

    /// Reads the list again (at start, and on `.activityChanged`).
    public func reload() async {
        view = await client.getActivity()
    }

    public func clearFinished() async {
        await client.clearFinishedActivity()
    }

    /// A download row's Cancel or Retry; other buttons are the shell's (recording, opening a page).
    public func run(_ action: ActivityAction, on item: ActivityItem) async {
        do {
            switch action {
            case .cancel: try await client.cancelModelDownload(id: item.subjectId)
            case .retry: try await client.startModelDownload(id: item.subjectId)
            case .pause, .resume, .stop, .open: break
            }
        } catch let error as ClientError {
            notice = error
        } catch {}
    }
}
