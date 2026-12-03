import Client
import Foundation
import Observation

/// The ⌘K palette: meetings and chats matching what is typed, from the backend's search, newest first.
@Observable @MainActor
public final class SearchViewModel {
    public var query = "" {
        didSet { scheduleSearch() }
    }
    public private(set) var results: [SessionHit] = []
    public private(set) var isSearching = false
    public private(set) var failure: ClientError?

    private let client: any BackendClient
    private var pending: Task<Void, Never>?
    /// Searching waits this long after the last keystroke.
    static let debounce: Duration = .milliseconds(150)
    static let limit = 30

    public init(client: any BackendClient) {
        self.client = client
    }

    private func scheduleSearch() {
        pending?.cancel()
        let text = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else {
            results = []
            isSearching = false
            return
        }
        isSearching = true
        pending = Task { [weak self] in
            try? await Task.sleep(for: Self.debounce)
            guard !Task.isCancelled else { return }
            await self?.search(text)
        }
    }

    func search(_ text: String) async {
        defer { isSearching = false }
        do {
            results = try await client.searchSessions(query: text, limit: Self.limit)
            failure = nil
        } catch let error as ClientError {
            failure = error
        } catch {}
    }

    /// Where a result opens.
    public func destination(of hit: SessionHit) -> Destination? {
        switch hit.sourceType {
        case "meeting": .meeting(id: hit.sourceId)
        case "chat": .chat(id: hit.sourceId)
        default: nil
        }
    }
}
