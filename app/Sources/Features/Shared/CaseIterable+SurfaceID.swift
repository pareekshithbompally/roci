/// A choice's id on a page's surface (a tab, a filter's option): its case's name, read back to the case.
extension CaseIterable where Self: Equatable {
    var surfaceID: String { String(describing: self) }

    init?(surfaceID: String) {
        guard let match = Self.allCases.first(where: { $0.surfaceID == surfaceID }) else { return nil }
        self = match
    }
}
