import SwiftUI

/// A list's selected row and the row whose details popover is open: the clicks and keys every list screen shares.
public struct ListSelection: Equatable, Sendable {
    public private(set) var selectedId: String?
    /// The row whose details show (at most one).
    public private(set) var detailsId: String?

    public init() {}

    /// A row that opens a page: selects it; a popover open on another row closes.
    public mutating func select(_ id: String) {
        selectedId = id
        if detailsId != id { detailsId = nil }
    }

    /// A click, ⓘ or Return: selects the row and shows its details; again on the same row closes them.
    public mutating func toggleDetails(_ id: String) {
        selectedId = id
        detailsId = detailsId == id ? nil : id
    }

    /// Return on the selected row.
    public mutating func toggleSelectedDetails() {
        if let selectedId { toggleDetails(selectedId) }
    }

    /// Shows `id`'s details from outside the list (a notice, ⌘K).
    public mutating func reveal(_ id: String) {
        selectedId = id
        detailsId = id
    }

    /// `id`'s popover closed (Esc, a click away); one a click just opened on another row stays.
    public mutating func closeDetails(_ id: String) {
        if detailsId == id { detailsId = nil }
    }

    /// ↑↓ over `ids` (the rows shown, in order): the next or previous row, the first when none is; details close.
    public mutating func move(_ step: Int, in ids: [String]) {
        guard !ids.isEmpty else { return }
        let next = selectedId.flatMap { ids.firstIndex(of: $0) }.map { ids[min(max($0 + step, 0), ids.count - 1)] }
        selectedId = next ?? ids.first
        detailsId = nil
    }

    /// A row that went away (deleted): nothing about it stays selected or open.
    public mutating func forget(_ id: String) {
        if selectedId == id { selectedId = nil }
        if detailsId == id { detailsId = nil }
    }

    /// Whether `id`'s details show, as its popover's binding: dismissing the popover calls `close`.
    public func details(of id: String, close: @escaping @MainActor (String) -> Void) -> Binding<Bool> {
        let shown = detailsId == id
        return Binding(get: { shown }, set: { if !$0 { close(id) } })
    }

    /// Everything cleared (another folder, a new search).
    public mutating func clear() {
        self = ListSelection()
    }
}
