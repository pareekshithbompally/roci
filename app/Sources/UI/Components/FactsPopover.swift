import SwiftUI

/// One figure: what it is and its value.
public struct Fact: Hashable, Sendable {
    public let label: String
    public let value: String

    public init(_ label: String, _ value: String) {
        self.label = label
        self.value = value
    }
}

/// A group of figures under an optional title, led by an optional meter (a share of something, tinted by its state).
public struct FactSection: Hashable {
    public let title: String?
    public let meter: Meter?
    public let facts: [Fact]

    /// A share of something, drawn as a bar in `tint`.
    public struct Meter: Hashable {
        public let fraction: Double
        public let tint: Color

        public init(_ fraction: Double, tint: Color) {
            self.fraction = fraction
            self.tint = tint
        }
    }

    public init(_ title: String? = nil, meter: Meter? = nil, facts: [Fact]) {
        self.title = title
        self.meter = meter
        self.facts = facts
    }
}

extension View {
    /// Read-only figures in a native popover (a reply's details, the context window): the design system's one popover,
    /// as figures in a menu read as disabled commands.
    public func factsPopover(isPresented: Binding<Bool>, sections: [FactSection]) -> some View {
        anchoredPopover(isPresented: isPresented, arrowEdge: .top) { FactsPanel(sections: sections) }
    }
}

/// Facts as rows: the label on the left in secondary, the value on the right edge in the text colour, digits even.
struct FactRows: View {
    let facts: [Fact]

    var body: some View {
        Grid(alignment: .leadingFirstTextBaseline, horizontalSpacing: Spacing.large, verticalSpacing: Spacing.xSmall) {
            ForEach(facts, id: \.self) { fact in
                GridRow {
                    Text(fact.label).foregroundStyle(Palette.secondaryText)
                    // The value takes the rest of the row, so it sits on the panel's right edge.
                    Text(fact.value)
                        .foregroundStyle(Palette.primaryText)
                        .monospacedDigit()
                        .multilineTextAlignment(.trailing)
                        .fixedSize(horizontal: false, vertical: true)
                        .frame(maxWidth: .infinity, alignment: .trailing)
                        .gridColumnAlignment(.trailing)
                }
            }
        }
    }
}

/// The figures, section by section: labels secondary, values in the text colour with even-width digits.
struct FactsPanel: View {
    let sections: [FactSection]

    var body: some View {
        VStack(alignment: .leading, spacing: Spacing.medium) {
            ForEach(Array(sections.enumerated()), id: \.offset) { index, section in
                if index > 0 { Divider() }
                VStack(alignment: .leading, spacing: Spacing.small) {
                    if let title = section.title {
                        Text(title).font(Typography.section).foregroundStyle(Palette.primaryText)
                    }
                    if let meter = section.meter {
                        ProgressView(value: meter.fraction).progressViewStyle(.linear).tint(meter.tint)
                    }
                    FactRows(facts: section.facts)
                }
            }
        }
        .font(Typography.body)
        .padding(Spacing.large)
        .frame(width: Layout.factsPanelWidth)
    }
}

#Preview("Facts popover") {
    FactsPanel(sections: [
        FactSection(
            "Context", meter: .init(0.42, tint: Palette.secondaryText),
            facts: [Fact("Used", "4,231 of 10,000 tokens")]),
        FactSection(facts: [Fact("Conversation so far", "3,960 tokens"), Fact("Last reply", "271 tokens")]),
    ])
    .background(Palette.page)
}
