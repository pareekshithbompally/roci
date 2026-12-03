import Client
import Foundation
import Observation

/// The main window's state: where it is, the sidebar's history, the recorder. The menu bar, links, App Intents and
/// shortcuts drive the app through its commands (`newChat`, `open`, `toggleRecording`, `showSearch`).
@Observable @MainActor
public final class ShellViewModel {
    public let client: any BackendClient
    public let appName: String
    public let capabilities: Capabilities

    public var destination: Destination? = .newChat
    public var isSearchPresented = false
    public private(set) var history: [SessionItem] = []
    public private(set) var hasMoreHistory = true
    public private(set) var isLoadingHistory = false
    public private(set) var historyError: ClientError?
    public private(set) var recorder: RecorderState = .idle
    /// macOS refused to start a recording for this permission: the window shows the permission checklist.
    public var missingPermission: PermissionKind?
    /// A failure to show briefly (start or stop failed).
    public var notice: ClientError?

    private static let pageSize = 50
    private var listening: Task<Void, Never>?

    public init(client: any BackendClient, appName: String) {
        self.client = client
        self.appName = appName
        capabilities = client.capabilities()
    }

    /// Loads the first page and the recorder, then follows the backend's events. Call once, when the window appears.
    public func start() async {
        await reloadHistory()
        recorder = (try? await client.getRecorderState()) ?? .idle
        guard listening == nil else { return }
        let events = client.events()
        listening = Task { [weak self] in
            for await event in events {
                await self?.receive(event)
            }
        }
    }

    public func stop() {
        listening?.cancel()
        listening = nil
    }

    // MARK: Commands

    public func newChat() {
        destination = .newChat
    }

    public func open(_ destination: Destination) {
        self.destination = destination
    }

    public func showSearch() {
        isSearchPresented = true
    }

    /// Starts a recording with the capture source from Settings › General, or stops the one running.
    public func toggleRecording() async {
        if recorder.meetingId != nil {
            await stopRecording(saveForLater: false)
        } else {
            await startRecording(title: nil)
        }
    }

    public func startRecording(title: String?, calendarEventId: String? = nil, calendarMeta: String? = nil) async {
        let source =
            (try? await client.readSetting(.defaultAudioSource, as: String.self)).flatMap(CaptureSource.init(rawValue:))
            ?? .systemAndMicrophone
        let input = RecordInput(
            source: source, title: title ?? Self.defaultTitle(), calendarEventId: calendarEventId,
            calendarMeta: calendarMeta)
        do {
            switch try await client.startRecording(input) {
            case .started(let id):
                recorder = (try? await client.getRecorderState()) ?? recorder
                destination = .meeting(id: id)
            case .missingPermission(let kind):
                missingPermission = kind
            }
        } catch let error as ClientError {
            notice = error
        } catch {}
    }

    public func stopRecording(saveForLater: Bool) async {
        do {
            _ = try await client.stopRecording(saveForLater: saveForLater)
            recorder = .idle
        } catch let error as ClientError {
            notice = error
        } catch {}
    }

    // MARK: History

    public func loadMoreHistory() async {
        guard hasMoreHistory, !isLoadingHistory else { return }
        await loadHistory(after: history.last?.cursor, replacing: false)
    }

    public func rename(_ item: SessionItem, to title: String) async {
        let title = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !title.isEmpty else { return }
        do {
            switch item {
            case .meeting(let meeting): try await client.renameMeeting(id: meeting.id, title: title)
            case .chat(let chat): try await client.renameChat(id: chat.id, title: title)
            }
            await reloadHistory()
        } catch let error as ClientError {
            notice = error
        } catch {}
    }

    /// Deletes the meeting (with its transcript, summary, notes, to-dos and recording) or chat. Leaves it first when
    /// it is open.
    public func delete(_ item: SessionItem) async {
        if isOpen(item) { destination = .newChat }
        history.removeAll { $0.id == item.id }
        do {
            switch item {
            case .meeting(let meeting): try await client.deleteMeeting(id: meeting.id)
            case .chat(let chat): try await client.deleteChat(id: chat.id)
            }
        } catch let error as ClientError {
            notice = error
            await reloadHistory()
        } catch {}
    }

    public func isOpen(_ item: SessionItem) -> Bool {
        switch (item, destination) {
        case (.meeting(let meeting), .meeting(let id)): meeting.id == id
        case (.chat(let chat), .chat(let id)): chat.id == id
        default: false
        }
    }

    func reloadHistory() async {
        await loadHistory(after: nil, replacing: true)
    }

    private func loadHistory(after cursor: ItemCursor?, replacing: Bool) async {
        isLoadingHistory = true
        defer { isLoadingHistory = false }
        let limit = replacing ? max(Self.pageSize, history.count) : Self.pageSize
        do {
            let page = try await client.listItems(before: cursor, limit: limit, filter: ItemFilter())
            history = replacing ? page : history + page
            hasMoreHistory = page.count == limit
            historyError = nil
        } catch let error as ClientError {
            historyError = error
        } catch {}
    }

    // MARK: Events

    private func receive(_ event: AppEvent) async {
        switch event {
        case .meetingUpdated, .chatSaved, .chatDeleted, .lagged:
            await reloadHistory()
        case .meetingDeleted(let id):
            if destination == .meeting(id: id) { destination = .newChat }
            await reloadHistory()
        case .recordingStarted, .recordingStopped, .recordingPauseChanged:
            recorder = (try? await client.getRecorderState()) ?? recorder
        default:
            break
        }
    }

    static func defaultTitle(now: Date = Date()) -> String {
        "Recording " + now.formatted(date: .abbreviated, time: .shortened)
    }
}
