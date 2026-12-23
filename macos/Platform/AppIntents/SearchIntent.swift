import AppIntents

/// Opens search on the words Siri was asked to look for.
@available(macOS 27.0, *)
@AppIntent(schema: .system.searchInApp)
struct SearchIntent: ShowInAppSearchResultsIntent {
    static let searchScopes: [StringSearchScope] = [.general]

    var criteria: StringSearchCriteria

    @Dependency private var session: AppSession

    @MainActor func perform() async throws -> some IntentResult {
        let shell = try await session.readyShell()
        session.showWindow()
        shell.showSearch(for: criteria.term)
        return .result()
    }
}
