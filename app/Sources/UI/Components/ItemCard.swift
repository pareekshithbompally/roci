import SwiftUI

/// A person or thing as a card in a `CardGrid`: its badge and name, the one thing to know about it, then its counts.
public struct ItemCard<Line: View>: View {
    private let title: String
    private let detail: String?
    private let badge: NameBadge.Mark
    private let count: String
    private let fact: String?
    private let late: String?
    private let isSelected: Bool
    private let line: Line
    @State private var isHovered = false

    /// `line`: the one thing to know, up to two lines; `count` at the foot's start, `fact` at its end, `late` after it in red.
    public init(
        _ title: String, detail: String? = nil, badge: NameBadge.Mark, count: String, fact: String? = nil,
        late: String? = nil, isSelected: Bool = false, @ViewBuilder line: () -> Line
    ) {
        self.title = title
        self.detail = detail
        self.badge = badge
        self.count = count
        self.fact = fact
        self.late = late
        self.isSelected = isSelected
        self.line = line()
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.snug) {
            HStack(spacing: Spacing.snug) {
                NameBadge(badge)
                VStack(alignment: .leading, spacing: .zero) {
                    Text(title).font(Typography.section).foregroundStyle(Palette.primaryText)
                    if let detail { Text(detail).font(Typography.callout) }
                }
                .lineLimit(1)
            }
            .frame(minHeight: Control.large)
            // Two lines kept whatever it says, so a row's cards stand level.
            ZStack(alignment: .topLeading) {
                Text(verbatim: " ").lineLimit(Layout.cardLines, reservesSpace: true).hidden()
                line.lineLimit(Layout.cardLines)
            }
            .font(Typography.body)
            HStack(spacing: Spacing.small) {
                Text(count)
                Spacer(minLength: .zero)
                foot
            }
            .font(Typography.figure)
            .lineLimit(1)
        }
        .foregroundStyle(Palette.secondaryText)
        .padding(Spacing.medium)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background { ground }
        .overlay {
            shape.strokeBorder(
                isSelected ? Palette.accent : Palette.hairline, lineWidth: isSelected ? Spacing.hairline : Spacing.pixel
            )
        }
        .contentShape(shape)
        .onHover { isHovered = $0 }
        .motion(Motion.quick, value: isHovered)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(title)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }

    private var shape: RoundedRectangle { RoundedRectangle(cornerRadius: Radius.card) }

    private var ground: some View {
        shape.fill(Palette.raised).overlay { if isHovered { shape.fill(Palette.fill) } }
    }

    /// "2 open to-dos · 1 late".
    @ViewBuilder private var foot: some View {
        if let fact {
            HStack(spacing: .zero) {
                Text(fact)
                if let late {
                    Text(MenuOption.factSeparator)
                    Text(late).foregroundStyle(Palette.failure)
                }
            }
        }
    }
}

/// A group's cards in rows, as many as fit at `Layout.cardMinWidth`.
public struct CardGrid<Content: View>: View {
    private let content: Content

    public init(@ViewBuilder content: () -> Content) {
        self.content = content()
    }

    /// How many cards stand side by side in `width`.
    nonisolated public static func columns(in width: CGFloat) -> Int {
        max(Int((width + Spacing.medium) / (Layout.cardMinWidth + Spacing.medium)), 1)
    }

    public var body: some View {
        LazyVGrid(
            columns: [GridItem(.adaptive(minimum: Layout.cardMinWidth), spacing: Spacing.medium)],
            spacing: Spacing.medium
        ) { content }
    }
}

#Preview("Item cards", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    CardGrid {
        ItemCard(
            "Ade Okafor", detail: "Last met 21 Dec", badge: .person("Ade Okafor"), count: "5 meetings",
            fact: "2 open to-dos", late: "1 late"
        ) {
            HStack(alignment: .firstTextBaseline, spacing: Spacing.compact) {
                CheckCircle(isOn: false, label: "Done") {}
                Text("Send the revised pricing to the vendor before the launch review").foregroundStyle(
                    Palette.primaryText)
            }
        }
        ItemCard("Northbank", detail: "Last discussed 21 Dec", badge: .symbol("building.2"), count: "3 meetings") {
            Text("Ade Okafor works at Northbank")
        }
        ItemCard("Beta Launch", badge: .symbol("folder"), count: "1 meeting", isSelected: true) { EmptyView() }
    }
    .padding(Layout.sectionGap)
    .background(Palette.page)
}
