import AppKit
import SwiftUI

/// A row a `ResultList` draws: its title and matched words, an optional excerpt, and its symbol.
public protocol ResultItem: Identifiable {
    var title: String { get }
    /// The title's matched words, as UTF-8 byte ranges.
    var titleRanges: [Range<Int>] { get }
    /// A search hit's excerpt, on a quieter line under the title.
    var detail: String? { get }
    var detailRanges: [Range<Int>] { get }
    var systemImage: String { get }
}

extension ResultItem {
    public var titleRanges: [Range<Int>] { [] }
    public var detail: String? { nil }
    public var detailRanges: [Range<Int>] { [] }
}

/// A titled group of a `ResultList`'s rows.
public struct ResultGroup<Item: ResultItem>: Identifiable {
    public var id: String { title }
    public let title: String
    public let items: [Item]

    public init(title: String, items: [Item]) {
        self.title = title
        self.items = items
    }

    /// The id `step` rows on from `id` across `groups`, kept within them; from the first row when `id` isn't there.
    public static func move(_ id: Item.ID?, by step: Int, in groups: [Self]) -> Item.ID? {
        let all = groups.flatMap(\.items)
        guard !all.isEmpty else { return nil }
        let index = all.firstIndex { $0.id == id } ?? 0
        return all[min(max(index + step, 0), all.count - 1)].id
    }

    /// The row `id` names, or the first when it names none.
    public static func item(_ id: Item.ID?, in groups: [Self]) -> Item? {
        let all = groups.flatMap(\.items)
        return all.first { $0.id == id } ?? all.first
    }
}

extension ResultGroup: Sendable where Item: Sendable {}

/// Grouped rows scrolling past `maxHeight`, one highlight moved by ↑↓ and the pointer alike (⌘K, the composer's @ and /).
public struct ResultList<Item: ResultItem, Trailing: View>: View {
    private let groups: [ResultGroup<Item>]
    private let phase: ListPhase
    private let empty: ListNote
    private let noMatch: ListNote
    private let maxHeight: CGFloat
    @Binding private var selection: Item.ID?
    private let onChoose: (Item) -> Void
    private let trailing: (Item) -> Trailing
    /// Where the pointer last was, so rows scrolling under a still pointer never take the selection.
    @State private var pointer: CGPoint?

    public init(
        _ groups: [ResultGroup<Item>], phase: ListPhase, empty: ListNote, noMatch: ListNote, maxHeight: CGFloat,
        selection: Binding<Item.ID?>, onChoose: @escaping (Item) -> Void,
        @ViewBuilder trailing: @escaping (Item) -> Trailing
    ) {
        self.groups = groups
        self.phase = phase
        self.empty = empty
        self.noMatch = noMatch
        self.maxHeight = maxHeight
        _selection = selection
        self.onChoose = onChoose
        self.trailing = trailing
    }

    public var body: some View {
        ScrollView {
            ScrollViewReader { proxy in
                LazyVStack(alignment: .leading, spacing: 0) {
                    PhasedList(phase, empty: empty, noMatch: noMatch) {
                        ForEach(groups) { group in
                            SidebarSectionLabel(group.title)
                            ForEach(group.items) { row($0) }
                        }
                    }
                }
                .padding(Spacing.small)
                .onChange(of: selection) { _, id in
                    if let id { proxy.scrollTo(id) }
                }
            }
        }
        .frame(maxHeight: maxHeight)
        .fixedSize(horizontal: false, vertical: true)
        .scrollEdgeFade()
    }

    private func row(_ item: Item) -> some View {
        Button {
            onChoose(item)
        } label: {
            Row(
                item.title, ranges: item.titleRanges,
                detail: item.detail.map { HighlightedText(text: $0, ranges: item.detailRanges) },
                systemImage: item.systemImage, isSelected: item.id == selection, hovers: false
            ) {
                trailing(item)
            }
        }
        .buttonStyle(.plain)
        // One highlight: a moving pointer moves the selection, as the arrow keys do.
        .onContinuousHover { hover in
            guard case .active = hover, NSEvent.mouseLocation != pointer else { return }
            pointer = NSEvent.mouseLocation
            selection = item.id
        }
    }
}

extension ResultList where Trailing == EmptyView {
    public init(
        _ groups: [ResultGroup<Item>], phase: ListPhase, empty: ListNote, noMatch: ListNote, maxHeight: CGFloat,
        selection: Binding<Item.ID?>, onChoose: @escaping (Item) -> Void
    ) {
        self.init(
            groups, phase: phase, empty: empty, noMatch: noMatch, maxHeight: maxHeight, selection: selection,
            onChoose: onChoose
        ) { _ in EmptyView() }
    }
}

/// A row for the previews.
private struct PreviewResult: ResultItem {
    let id: String
    let title: String
    let systemImage: String
}

#Preview("Result list", traits: .fixedLayout(width: Layout.paletteWidth, height: Layout.previewTall)) {
    @Previewable @State var selection: String? = "standup"
    let groups = [
        ResultGroup(
            title: "Meetings",
            items: [
                PreviewResult(id: "standup", title: "Weekly standup", systemImage: "waveform"),
                PreviewResult(id: "launch", title: "Launch review", systemImage: "waveform"),
            ]),
        ResultGroup(
            title: "Knowledge",
            items: [PreviewResult(id: "plan", title: "Launch plan.pdf", systemImage: "doc.richtext")]
        ),
    ]
    ResultList(
        groups, phase: .loaded, empty: ListNote("Nothing yet"), noMatch: ListNote("No matches"),
        maxHeight: Layout.completionListMaxHeight, selection: $selection, onChoose: { _ in }
    )
    .floatingSurface(cornerRadius: Radius.card)
    .padding(Spacing.xLarge)
    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
    .background(Palette.page)
}
