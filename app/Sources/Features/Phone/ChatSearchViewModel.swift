#if os(iOS)
    import Client
    import Foundation
    import Observation
    import UI

    /// Search over the chats on the Mac: the hits for what is typed, a page at a time.
    @Observable @MainActor
    final class ChatSearchViewModel {
        var query = "" {
            didSet { if query != oldValue { schedule() } }
        }
        private let client: any BackendClient
        private let found = PagedList<TextHit, String, Void>(failure: SharedCopy.searchFailed)
        /// What the hits shown are for; empty before the first search.
        private var searched = ""
        private let typing = TypingPause()

        init(client: any BackendClient) {
            self.client = client
        }

        private var typed: String { query.trimmingCharacters(in: .whitespacesAndNewlines) }

        var hits: [TextHit] { searched.isEmpty ? [] : found.items }
        /// Nil until something is searched for.
        var phase: ListPhase? { searched.isEmpty ? nil : found.phase(matching: true) }
        var paging: Paging { found.paging(matching: true) }

        /// The hits shown, read again.
        func refresh() async {
            if !searched.isEmpty { await found.refresh() }
        }

        private func schedule() {
            typing.cancel()
            let text = typed
            guard !text.isEmpty else { return searched = "" }
            typing.restart { [weak self] in
                guard let self else { return }
                searched = text
                await found.load { [client] after, limit in
                    let page = try await client.search(query: text, kinds: [.chat], cursor: after, limit: limit)
                    return .init(items: page.hits, next: page.next)
                }
            }
        }
    }
#endif
