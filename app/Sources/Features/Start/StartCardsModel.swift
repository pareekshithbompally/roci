import Client
import Foundation
import Observation
import UI

/// The new chat page's suggestions, kept current while the page shows.
@Observable @MainActor
public final class StartCardsModel {
    private let client: any BackendClient
    /// As last read, so the page shows them from its first frame.
    public private(set) var cards: [StartCard] = []
    /// Does what a card offers: the shell's part.
    @ObservationIgnored var take: @MainActor (StartCard) async -> Void = { _ in }
    /// Reads again when Rust said a meeting's offer opens or closes, or one ends.
    private let nextChange = NextDeadline()

    public init(client: any BackendClient) {
        self.client = client
    }

    /// Read now, then once for each burst of changes, until the page goes.
    func follow() async {
        let changes = client.changes(\.changesStartCards)
        await reload()
        for await _ in changes {
            await reload()
            try? await Task.sleep(for: Motion.saveDebounce)
        }
        nextChange.cancel()
    }

    /// Suggestions that can't be read leave the page plain: nobody asked for them.
    private func reload() async {
        let page = (try? await client.getStartPage()) ?? StartPage()
        guard !Task.isCancelled else { return }
        cards = page.cards
        nextChange.schedule(page.nextChangeAt) { [weak self] in await self?.reload() }
    }
}

extension AppEvent {
    /// It may change what the new chat page suggests.
    fileprivate nonisolated var changesStartCards: Bool {
        self == .settingChanged(.hideStartCards) || changesEntities || changesCalendar || changesRoutines
    }
}
