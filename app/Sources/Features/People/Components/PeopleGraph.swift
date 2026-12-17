import Client
import SwiftUI
import UI

/// People & Projects as a graph: what each colour is at its foot, and the lit point's name, facts and Open beside it.
struct PeopleGraph: View {
    @Bindable var model: PeopleViewModel
    @Environment(\.openDestination) private var openDestination

    var body: some View {
        Group {
            if model.graphFailed {
                FailureNote(PeopleCopy.loadFailed).frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if model.graph?.nodes.isEmpty == true {
                PeopleView.emptyNote.frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                canvas
            }
        }
        .motion(Motion.standard, value: model.graph == nil)
    }

    private var canvas: some View {
        let nodes = model.nodes
        // The most central comes first, so the rest are sized against it.
        let most = max(nodes.first?.rank ?? 1, .leastNonzeroMagnitude)
        return GraphCanvas(
            points: nodes.map {
                GraphPoint(id: $0.id, title: $0.label, tint: Self.tint($0.kind), weight: min($0.rank / most, 1))
            },
            links: model.links, matches: model.matches, selection: $model.lit, onOpen: open
        )
        .overlay(alignment: .topLeading) {
            if model.focus != nil {
                Button(PeopleCopy.showEveryone, action: model.showEveryone)
                    .buttonStyle(.chip)
                    .padding(Layout.sectionGap)
            }
        }
        .overlay(alignment: .bottomTrailing) { card.padding(Layout.sectionGap) }
        // A row of its own, so it never covers a name.
        .safeAreaInset(edge: .bottom, alignment: .leading, spacing: .zero) { legend.padding(Layout.sectionGap) }
        .motion(Motion.quick, value: model.lit)
    }

    /// The kinds in the legend's order, each with its colour from the chart series.
    private static let kinds: [(kind: String, title: String)] = [
        ("person", PeopleCopy.show(.person)), ("organization", PeopleCopy.show(.organization)),
        ("project", PeopleCopy.show(.project)), ("meeting", PeopleCopy.meetings), ("fact", PeopleCopy.memories),
    ]

    private static func tint(_ kind: String) -> Color {
        let index = kinds.firstIndex { $0.kind == kind } ?? 0
        return Palette.categories[index % Palette.categories.count]
    }

    private var legend: some View {
        HStack(spacing: Spacing.medium) {
            ForEach(Self.kinds, id: \.kind) { entry in
                HStack(spacing: Spacing.xSmall) {
                    Circle().fill(Self.tint(entry.kind)).frame(width: Layout.legendDot, height: Layout.legendDot)
                    Text(entry.title)
                }
            }
        }
        .font(Typography.caption)
        .foregroundStyle(Palette.secondaryText)
        .allowsHitTesting(false)
    }

    @ViewBuilder private var card: some View {
        if let node = model.litNode {
            HStack(spacing: Spacing.large) {
                VStack(alignment: .leading, spacing: Spacing.hairline) {
                    Text(node.label).font(Typography.section).foregroundStyle(Palette.primaryText).lineLimit(2)
                    Text(model.entity(node.id).map(PeopleCopy.facts) ?? PeopleCopy.kind(node.kind))
                        .font(Typography.callout)
                        .foregroundStyle(Palette.secondaryText)
                }
                if node.destination != nil {
                    Button(PeopleCopy.open) { open(node.id) }.action(.secondary)
                }
            }
            .padding(Spacing.medium)
            .frame(maxWidth: Layout.detailsPopoverWidth)
            .fixedSize()
            .floatingSurface(cornerRadius: Radius.card)
            .transition(.opacity)
        }
    }

    private func open(_ id: String) {
        if let destination = model.graph?.nodes.first(where: { $0.id == id })?.destination {
            openDestination(destination)
        }
    }
}
