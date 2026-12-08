import SwiftUI

/// The labelled glass button floating at a page's bottom right: one action runs from it, several open from it as a
/// native menu. It never becomes a close button and never opens an overlay.
public struct FloatingAction: View {
    private let title: String
    private let glyph: Glyph?
    private let actions: [PageAction]

    public init(_ title: String, glyph: Glyph? = nil, actions: [PageAction]) {
        self.title = title
        self.glyph = glyph
        self.actions = actions
    }

    public var body: some View {
        Group {
            if actions.count == 1, let only = actions.first {
                Button(action: only.action) { label }
                    .buttonStyle(.glass)
            } else {
                Menu {
                    ForEach(actions) { action in
                        Button(action: action.action) { action.label }
                    }
                } label: {
                    label
                }
                .menuStyle(.button)
                .menuIndicator(.hidden)
                .buttonStyle(.glass)
            }
        }
        .buttonBorderShape(.capsule)
        .controlSize(.large)
    }

    private var label: some View {
        HStack(spacing: Spacing.compact) {
            glyph?.view(style: .line, tint: Palette.secondaryText, size: IconSize.small)
            Text(title).font(Typography.section).foregroundStyle(Palette.primaryText)
        }
    }
}

extension View {
    /// Floats `FloatingAction` at the page's bottom right, the section gap in from its edges; none without actions.
    public func floatingAction(_ title: String, glyph: Glyph? = nil, actions: [PageAction]) -> some View {
        overlay(alignment: .bottomTrailing) {
            if !actions.isEmpty {
                FloatingAction(title, glyph: glyph, actions: actions).padding(Layout.sectionGap)
            }
        }
    }
}

#Preview("Floating action", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    Palette.page
        .overlay(alignment: .bottomLeading) {
            FloatingAction(
                "New", glyph: .symbol("plus"),
                actions: [
                    PageAction("Chat", systemImage: "bubble.left") {}, PageAction("New to-do", systemImage: "plus") {},
                ]
            )
            .padding(Layout.sectionGap)
        }
        .floatingAction("Ask", glyph: .mark, actions: [PageAction("Ask") {}])
}
