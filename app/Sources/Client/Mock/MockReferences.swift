import Foundation

/// The mock's "@", with the backend's order: the whole name, its start, a word's start, then anywhere.
enum MockReferences {
    private static let recentRows = 4
    private static let groupRows = 5
    private static let groups = ReferenceGroup.allCases.filter { $0 != .recent }

    /// The page of `rows` (each group's, newest first) that `words` find.
    static func find(_ rows: [ReferenceGroup: [ReferenceRow]], words: String, group: ReferenceGroup?) -> ReferencePage {
        let words = words.trimmingCharacters(in: .whitespaces).lowercased()
        if let group { return ReferencePage(sections: [.init(group, rows: match(rows[group] ?? [], words))]) }
        guard !words.isEmpty else {
            let dated = rows.values.flatMap(\.self).filter { $0.at != nil }
            let newest = dated.sorted {
                ($0.isLive ? 1 : 0, $0.at ?? .distantPast) > ($1.isLive ? 1 : 0, $1.at ?? .distantPast)
            }
            return ReferencePage(
                sections: [.init(.recent, rows: Array(newest.prefix(recentRows)))] + groups.map { .init($0, rows: []) })
        }
        let found = groups.map {
            ReferencePage.Section($0, rows: Array(match(rows[$0] ?? [], words).prefix(groupRows)))
        }
        let filled = found.filter { !$0.rows.isEmpty }
        return ReferencePage(sections: filled.sorted { rank($0.rows[0], words) < rank($1.rows[0], words) })
    }

    private static func match(_ rows: [ReferenceRow], _ words: String) -> [ReferenceRow] {
        guard !words.isEmpty else { return rows }
        let marked = rows.compactMap { row -> ReferenceRow? in
            var row = row
            row.labelRanges = MockSearch.substringRanges(row.reference.label, [words])
            return row.labelRanges.isEmpty ? nil : row
        }
        return marked.sorted { rank($0, words) < rank($1, words) }
    }

    /// Smaller is closer; between equals the shorter name.
    private static func rank(_ row: ReferenceRow, _ words: String) -> (Int, Int) {
        let name = row.reference.label.lowercased()
        let closeness =
            if name == words { 0 } else if name.hasPrefix(words) { 1 } else if name.contains(" " + words) { 2 } else {
                3
            }
        return (closeness, name.count)
    }
}
