import Client
import Foundation
import Observation

/// A name being typed, and who or what in People & Projects is known by it.
@Observable @MainActor
public final class NameSearch {
    /// How many matches are offered at once.
    private static let limit = 4

    public var query: String
    private var found: [Entity] = []
    private let client: any BackendClient

    init(client: any BackendClient, query: String = "") {
        self.client = client
        self.query = query
    }

    public var typed: String { query.trimmingCharacters(in: .whitespaces) }

    /// The matches, but for the names in `taken`.
    public func suggestions(without taken: [String]) -> [Entity] {
        typed.isEmpty ? [] : found.filter { entity in !taken.contains { Self.isSame($0, entity.name) } }
    }

    public func search() async {
        let read = typed.isEmpty ? [] : try? await client.findEntities(query: typed, kind: nil, limit: Self.limit)
        guard !Task.isCancelled else { return }
        found = (read ?? []).map(\.entity)
    }

    static func isSame(_ a: String, _ b: String) -> Bool { a.localizedCaseInsensitiveCompare(b) == .orderedSame }
}
