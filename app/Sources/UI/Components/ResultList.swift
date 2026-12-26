import SwiftUI

/// A row a `ResultList` draws: its title and matched words, what goes with it, and its symbol.
public protocol ResultItem: Identifiable {
    var title: String { get }
    /// The title's matched words, as UTF-8 byte ranges.
    var titleRanges: [Range<Int>] { get }
    /// A search hit's excerpt, on a quieter line under the title.
    var detail: String? { get }
    var detailRanges: [Range<Int>] { get }
    /// What it is, quietly beside its title.
    var note: String? { get }
    var systemImage: String { get }
    /// Off: greyed, and passed over by the highlight.
    var isEnabled: Bool { get }
}

extension ResultItem {
    public var titleRanges: [Range<Int>] { [] }
    public var detail: String? { nil }
    public var detailRanges: [Range<Int>] { [] }
    public var note: String? { nil }
    public var isEnabled: Bool { true }
}

/// A group of a `ResultList`'s rows, under its title when it has one.
public struct ResultGroup<Item: ResultItem>: Identifiable {
    public var id: String { title ?? "" }
    public let title: String?
    public let items: [Item]

    public init(title: String?, items: [Item]) {
        self.title = title
        self.items = items
    }

    /// The id `step` rows on from `id` across `groups`, kept within them; from the first row when `id` isn't there.
    public static func move(_ id: Item.ID?, by step: Int, in groups: [Self]) -> Item.ID? {
        let all = usable(in: groups)
        guard !all.isEmpty else { return nil }
        let index = all.firstIndex { $0.id == id } ?? 0
        return all[min(max(index + step, 0), all.count - 1)].id
    }

    /// The row `id` names, or the first when it names none.
    public static func item(_ id: Item.ID?, in groups: [Self]) -> Item? {
        let all = usable(in: groups)
        return all.first { $0.id == id } ?? all.first
    }

    /// The rows the highlight may be on.
    private static func usable(in groups: [Self]) -> [Item] { groups.flatMap(\.items).filter(\.isEnabled) }
}

extension ResultGroup: Sendable where Item: Sendable {}

/// What a `ResultList` is inside of, over its rows: its name, and the way back out where there is one.
public struct ResultHeader {
    fileprivate let title: String
    fileprivate let onBack: (() -> Void)?

    public init(_ title: String, onBack: (() -> Void)? = nil) {
        self.title = title
        self.onBack = onBack
    }
}

/// Grouped rows scrolling past `maxHeight`, one highlight moved by ↑↓ and the pointer alike (⌘K, the composer's "@").
public struct ResultList<Item: ResultItem, Trailing: View>: View {
    private let groups: [ResultGroup<Item>]
    private let phase: ListPhase
    private let header: ResultHeader?
    private let empty: ListNote
    private let noMatch: ListNote
    private let maxHeight: CGFloat
    private let retry: (() -> Void)?
    @Binding private var selection: Item.ID?
    private let onChoose: (Item) -> Void
    private let trailing: (Item) -> Trailing
    /// Where the pointer last was, so rows scrolling under a still pointer never take the selection.
    @State private var pointer: CGPoint?

    public init(
        _ groups: [ResultGroup<Item>], phase: ListPhase, header: ResultHeader? = nil, empty: ListNote,
        noMatch: ListNote, maxHeight: CGFloat, selection: Binding<Item.ID?>, retry: (() -> Void)? = nil,
        onChoose: @escaping (Item) -> Void,
        @ViewBuilder trailing: @escaping (Item) -> Trailing
    ) {
        self.groups = groups
        self.phase = phase
        self.header = header
        self.empty = empty
        self.noMatch = noMatch
        self.maxHeight = maxHeight
        self.retry = retry
        _selection = selection
        self.onChoose = onChoose
        self.trailing = trailing
    }

    public var body: some View {
        ScrollView {
            ScrollViewReader { proxy in
                LazyVStack(alignment: .leading, spacing: 0) {
                    if let header { label(header) }
                    PhasedList(phase, empty: empty, noMatch: noMatch, retry: retry) {
                        ForEach(groups) { group in
                            if let title = group.title { SidebarSectionLabel(title) }
                            ForEach(group.items) { item in
                                ResultRow(
                                    item: item, selection: $selection, pointer: $pointer, onChoose: onChoose,
                                    trailing: trailing)
                            }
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

    @ViewBuilder private func label(_ header: ResultHeader) -> some View {
        if let onBack = header.onBack {
            Button(action: onBack) {
                Row(header.title, systemImage: "chevron.left", size: .compact)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(String(localized: "Back from \(header.title)"))
        } else {
            SidebarSectionLabel(header.title)
        }
    }
}

/// One row of a `ResultList`. It reads the highlight itself, so one already shown lets go of it when a group comes in above.
private struct ResultRow<Item: ResultItem, Trailing: View>: View {
    let item: Item
    @Binding var selection: Item.ID?
    @Binding var pointer: CGPoint?
    let onChoose: (Item) -> Void
    let trailing: (Item) -> Trailing

    /// Where the pointer is, on the Mac's screen; an iPad's pointer is only known by its place in the window.
    private static func pointer(at place: CGPoint) -> CGPoint {
        #if os(macOS)
            NSEvent.mouseLocation
        #else
            place
        #endif
    }

    var body: some View {
        Button {
            onChoose(item)
        } label: {
            Row(
                item.title, ranges: item.titleRanges,
                detail: item.detail.map { HighlightedText(text: $0, ranges: item.detailRanges) },
                note: item.note, systemImage: item.systemImage, isSelected: item.isEnabled && item.id == selection,
                hovers: false
            ) {
                trailing(item)
            }
        }
        .buttonStyle(.plain)
        .disabled(!item.isEnabled)
        // One highlight: a moving pointer moves the selection, as the arrow keys do.
        .onContinuousHover(coordinateSpace: .global) { hover in
            guard case .active(let place) = hover, item.isEnabled else { return }
            let now = Self.pointer(at: place)
            guard now != pointer else { return }
            pointer = now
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
struct PreviewResult: ResultItem {
    let id: String
    let title: String
    var note: String?
    let systemImage: String
    var isEnabled = true
}

#Preview("Result list", traits: .fixedLayout(width: Layout.paletteWidth, height: Layout.previewTall)) {
    @Previewable @State var selection: String? = "standup"
    let groups = [
        ResultGroup(
            title: "Meetings",
            items: [
                PreviewResult(id: "standup", title: "Weekly standup", systemImage: "waveform"),
                PreviewResult(id: "launch", title: "Launch review", note: "Tuesday", systemImage: "waveform"),
                PreviewResult(id: "search", title: "Web Search", systemImage: "globe", isEnabled: false),
            ]),
        ResultGroup(
            title: "Knowledge",
            items: [PreviewResult(id: "plan", title: "Launch plan.pdf", systemImage: "doc.richtext")]
        ),
    ]
    ResultList(
        groups, phase: .loaded, header: ResultHeader("Everything") {}, empty: ListNote("Nothing yet"),
        noMatch: ListNote("No matches"),
        maxHeight: Layout.pickerMaxHeight, selection: $selection, onChoose: { _ in }
    ) { item in
        if !item.isEnabled { Text("Not available") }
    }
    .floatingSurface(cornerRadius: Radius.card)
    .padding(Spacing.xLarge)
    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
    .background(Palette.page)
}
