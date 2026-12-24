import SwiftUI

/// A one-line row (sidebar, menus, the palette): an optional glyph and the title, 32 high, hover and selected grounds.
public struct Row<Trailing: View>: View {
    public enum Size {
        /// Sidebar and menu rows: body type, 32 high.
        case regular
        /// Rows inside content (thinking, tools, suggestions): callout type, 28 high.
        case compact
    }

    private let title: String
    private let ranges: [Range<Int>]
    private let detail: HighlightedText?
    private let note: String?
    private let glyph: Glyph?
    private let indent: CGFloat
    private let tint: Color
    private let size: Size
    private let isSelected: Bool
    private let lines: Int
    /// Draws its own hover ground; off in a list whose selection follows the pointer (the palette), so one row is lit.
    private let hovers: Bool
    private let trailing: Trailing
    @State private var isHovered = false

    /// `ranges`: matched words in the title; `detail`: an excerpt on a line under it; `note`: what it is, beside it;
    /// `indent`: how far its words stand in from the ground (an outline's levels).
    public init(
        _ title: String, ranges: [Range<Int>] = [], detail: HighlightedText? = nil, note: String? = nil, glyph: Glyph?,
        indent: CGFloat = .zero, tint: Color = Palette.secondaryText, size: Size = .regular, isSelected: Bool = false,
        lines: Int = 1, hovers: Bool = true, @ViewBuilder trailing: () -> Trailing
    ) {
        self.title = title
        self.ranges = ranges
        self.detail = detail
        self.note = note
        self.glyph = glyph
        self.indent = indent
        self.tint = tint
        self.size = size
        self.isSelected = isSelected
        self.lines = lines
        self.hovers = hovers
        self.trailing = trailing()
    }

    public var body: some View {
        // A title that wraps keeps its glyph on its first line.
        HStack(alignment: lines > 1 ? .firstTextBaseline : .center, spacing: Spacing.small) {
            glyph?.view(style: .line, tint: tint)
            VStack(alignment: .leading, spacing: .zero) {
                HighlightedText(text: title, ranges: ranges).lineLimit(lines).truncationMode(.tail)
                detail?
                    .font(Typography.callout)
                    // A heavier row is heavier in its title alone.
                    .fontWeight(Typography.regularWeight)
                    .foregroundStyle(Palette.secondaryText)
                    .lineLimit(1)
                    .truncationMode(.tail)
            }
            .layoutPriority(1)
            if let note {
                Text(note)
                    .font(Typography.callout)
                    .foregroundStyle(Palette.tertiaryText)
                    .lineLimit(1)
                    .truncationMode(.tail)
            }
            Spacer(minLength: 0)
            trailing
        }
        .font(size == .regular ? Typography.body : Typography.callout)
        .foregroundStyle(Palette.primaryText)
        .padding(.leading, indent)
        .padding(.horizontal, Spacing.snug)
        .padding(.vertical, size == .regular ? Spacing.xSmall : Spacing.hairline)
        .frame(minHeight: size == .regular ? Control.medium : Control.small)
        .background(ground, in: .rect(cornerRadius: Radius.small))
        .contentShape(.rect)
        .onHover { isHovered = $0 }
    }

    private var ground: Color {
        isSelected ? Palette.pressed : hovers && isHovered ? Palette.fill : .clear
    }
}

extension Row {
    /// A row led by an SF Symbol.
    public init(
        _ title: String, ranges: [Range<Int>] = [], detail: HighlightedText? = nil, note: String? = nil,
        systemImage: String? = nil, tint: Color = Palette.secondaryText, size: Size = .regular,
        isSelected: Bool = false, hovers: Bool = true,
        @ViewBuilder trailing: () -> Trailing
    ) {
        self.init(
            title, ranges: ranges, detail: detail, note: note, glyph: systemImage.map(Glyph.symbol), tint: tint,
            size: size,
            isSelected: isSelected, hovers: hovers, trailing: trailing)
    }
}

extension Row where Trailing == EmptyView {
    /// `lines`: how many lines the title may wrap to (a follow-up suggestion reads whole in two).
    public init(
        _ title: String, systemImage: String? = nil, tint: Color = Palette.secondaryText, size: Size = .regular,
        isSelected: Bool = false, lines: Int = 1
    ) {
        self.init(
            title, glyph: systemImage.map(Glyph.symbol), tint: tint, size: size, isSelected: isSelected, lines: lines
        ) { EmptyView() }
    }

    public init(_ title: String, glyph: Glyph?, size: Size = .regular, isSelected: Bool = false) {
        self.init(title, glyph: glyph, size: size, isSelected: isSelected) { EmptyView() }
    }
}

#Preview("Rows") {
    VStack(spacing: 0) {
        Row("Search", systemImage: "magnifyingglass") { KeyCaps(["⌘", "K"]) }
        Row("Weekly Review", note: "What moved, what slipped, what is next", systemImage: "doc.text") { Text("Off") }
        Row("Selected", systemImage: "checklist", isSelected: true)
        Row("Weekly standup", systemImage: "waveform")
        Row("Launch checklist", systemImage: "bubble.left")
        Row(
            "A very long title that has to truncate before it reaches the edge of the sidebar",
            systemImage: "bubble.left")
        Row("Failed recording", systemImage: "exclamationmark.circle", tint: Palette.failure)
        Row("GPT-4.1 mini", glyph: .logo("openai"))
        Row("Compact row", systemImage: "sparkle", size: .compact)
    }
    .frame(width: Layout.sidebarIdeal)
    .padding(Spacing.small)
    .background(Palette.sidebar)
}

#Preview("Row two lines", traits: .fixedLayout(width: Layout.sidebarIdeal, height: Layout.previewShort)) {
    Row(
        "What did we decide about the launch date, and who owns the follow-up?", systemImage: "arrow.right",
        size: .compact, lines: 2
    )
    .padding(Spacing.small)
    .background(Palette.page)
}
