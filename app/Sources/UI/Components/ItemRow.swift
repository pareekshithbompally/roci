import SwiftUI

/// What a list row says in its fact's place: words, or a state that needs seeing (running, waiting, wrong).
public enum RowFact: Equatable {
    case text(String, systemImage: String? = nil)
    case state(String, tone: StatusBadge.Tone, systemImage: String)
}

/// How a list row's title and context share their room.
public enum RowShare: Sendable {
    /// The title leads: about two thirds.
    case title
    /// Half each, where the context is as telling (a routine's last result).
    case even

    var ofTitle: CGFloat { self == .title ? Layout.rowTitleShare : Layout.rowEvenShare }
}

/// The one row of every page: its glyph, title, context, one fact and when; short of room it folds to two lines.
/// Its glyph and its end sit on the page's edges, its ground reaching a little past them.
public struct ItemRow<Leading: View>: View {
    private let title: String
    private let ranges: [Range<Int>]
    private let context: String?
    private let fact: RowFact?
    private let when: String?
    private let isLate: Bool
    private let isNew: Bool
    private let isSelected: Bool
    private let hovers: Bool
    private let share: RowShare
    private let details: RowDetails?
    private let leading: Leading
    @State private var isHovered = false

    /// `ranges`: matched words in the title; `isLate`: `when` has passed; `isNew`: not opened yet, its title heavier;
    /// `hovers`: off for a row that opens nothing; `details`: what its ⓘ shows, nil for a row that opens a page.
    public init(
        _ title: String, ranges: [Range<Int>] = [], context: String? = nil, fact: RowFact? = nil, when: String? = nil,
        isLate: Bool = false, isNew: Bool = false, isSelected: Bool = false, hovers: Bool = true,
        share: RowShare = .title, details: RowDetails? = nil, @ViewBuilder leading: () -> Leading
    ) {
        self.title = String(title.prefix(Layout.rowTitleCharacters))
        self.ranges = ranges
        self.context = context
        self.fact = fact
        self.when = when
        self.isLate = isLate
        self.isNew = isNew
        self.isSelected = isSelected
        self.hovers = hovers
        self.share = share
        self.details = details
        self.leading = leading()
    }

    public var body: some View {
        RowLayout(share: share.ofTitle) {
            leading
                .foregroundStyle(Palette.secondaryText)
                .frame(width: IconSize.rowGlyph)
                .layoutValue(key: RowPart.self, value: .glyph)
            HighlightedText(text: title, ranges: ranges)
                .font(isNew ? Typography.section : Typography.body)
                .foregroundStyle(Palette.primaryText)
                .layoutValue(key: RowPart.self, value: .title)
            if let context, !context.isEmpty {
                Text(context).layoutValue(key: RowPart.self, value: .context)
            }
            if let fact { factView(fact).layoutValue(key: RowPart.self, value: .fact) }
            if let when, !when.isEmpty {
                Text(when)
                    .foregroundStyle(isLate ? Palette.failure : Palette.secondaryText)
                    .layoutValue(key: RowPart.self, value: .when)
            }
            if let details {
                InfoButton(isVisible: isHovered || isSelected, details: details)
                    .layoutValue(key: RowPart.self, value: .details)
            }
        }
        .font(Typography.figure)
        .foregroundStyle(Palette.secondaryText)
        .lineLimit(1)
        .truncationMode(.tail)
        .padding(.horizontal, Spacing.snug)
        .background(ground, in: .rect(cornerRadius: Radius.small))
        .contentShape(.rect)
        .onHover { isHovered = $0 }
        .padding(.horizontal, -Spacing.snug)
        .motion(Motion.quick, value: isHovered)
    }

    private var ground: Color {
        isSelected ? Palette.pressed : hovers && isHovered ? Palette.fill : .clear
    }

    @ViewBuilder private func factView(_ fact: RowFact) -> some View {
        switch fact {
        case .text(let words, let symbol?): Label(words, systemImage: symbol).labelStyle(.titleAndIcon)
        case .text(let words, nil): Text(words)
        case .state(let words, let tone, let symbol): StatusBadge(words, tone: tone, systemImage: symbol)
        }
    }
}

extension ItemRow where Leading == RowSymbol {
    /// A row led by an SF Symbol, grey unless its `tint` says how it stands.
    public init(
        _ title: String, systemImage: String, tint: Color = Palette.secondaryText, context: String? = nil,
        fact: RowFact? = nil, when: String? = nil, isLate: Bool = false, isNew: Bool = false, isSelected: Bool = false,
        hovers: Bool = true, share: RowShare = .title
    ) {
        self.init(
            title, context: context, fact: fact, when: when, isLate: isLate, isNew: isNew, isSelected: isSelected,
            hovers: hovers, share: share
        ) { RowSymbol(systemImage, tint: tint) }
    }
}

/// The line symbol leading a list row.
public struct RowSymbol: View {
    private let systemImage: String
    private let tint: Color

    public init(_ systemImage: String, tint: Color = Palette.secondaryText) {
        self.systemImage = systemImage
        self.tint = tint
    }

    public var body: some View {
        Glyph.symbol(systemImage).view(style: .line, tint: tint)
    }
}

#Preview("Item rows", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewTall)) {
    let long = "Send the revised call script to the vendor before the launch readiness review with the platform team"
    VStack(alignment: .leading, spacing: Layout.sectionGap) {
        ForEach(
            [Layout.pageWideColumn, Layout.pageColumn, Layout.compactWidth, Layout.paneWidths.lowerBound], id: \.self
        ) {
            width in
            VStack(spacing: Spacing.hairline) {
                ItemRow(
                    long, context: "Launch Readiness and Career Planning",
                    fact: .text("4:00 PM", systemImage: "bell.fill"), when: "Yesterday", isLate: true, isSelected: true,
                    details: .preview
                ) { CheckCircle(isOn: false, label: "Done") {} }
                ItemRow(
                    "Meeting Brief", systemImage: "clock", context: "Priya wants the pricing answer first",
                    fact: .state("Failed", tone: .failure, systemImage: "exclamationmark.triangle"), when: "8:45 AM",
                    isNew: true, share: .even)
                ItemRow("Sam Rivera", systemImage: "person", when: "14 meetings")
            }
            .frame(width: width)
        }
    }
    .padding(Layout.sectionGap)
    .background(Palette.page)
}
