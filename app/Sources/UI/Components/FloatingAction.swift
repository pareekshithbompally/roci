import SwiftUI

/// A page's floating action: its glyph (the Roci mark for Ask) in a glass circle at the page's bottom right. One action
/// runs from it, several open from it as a native menu, and a panel (a mini chat) opens above it, inline over the page.
/// It keeps its glyph whether its panel is open or not.
public struct FloatingAction: View {
    private let title: String
    private let glyph: Glyph
    private let actions: [PageAction]

    public init(_ title: String, glyph: Glyph, actions: [PageAction]) {
        self.title = title
        self.glyph = glyph
        self.actions = actions
    }

    public var body: some View {
        if actions.count == 1, let only = actions.first {
            Button(action: only.action) { circle }
                .buttonStyle(.plain)
                .help(title)
                .accessibilityLabel(Text(title))
        } else {
            Menu {
                ForEach(actions) { action in
                    Button(action: action.action) { action.label }
                }
            } label: {
                circle
            }
            .menuStyle(.button)
            .menuIndicator(.hidden)
            .buttonStyle(.plain)
            .help(title)
            .accessibilityLabel(Text(title))
        }
    }

    private var circle: some View {
        glyph.view(style: .line, tint: Palette.primaryText, size: IconSize.large)
            .frame(width: Layout.floatingActionSize, height: Layout.floatingActionSize)
            .contentShape(.circle)
            .glassEffect(.regular.interactive(), in: .circle)
    }
}

/// The panel a floating action opens: the page's own ground in a card above the circle, closed by the circle or Esc.
private struct FloatingPanel<Panel: View>: ViewModifier {
    let title: String
    let glyph: Glyph
    @Binding var isPresented: Bool
    let panel: Panel
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func body(content: Content) -> some View {
        content.overlay(alignment: .bottomTrailing) {
            VStack(alignment: .trailing, spacing: Spacing.medium) {
                if isPresented {
                    panel
                        .frame(width: Layout.floatingPanelWidth, height: Layout.floatingPanelHeight)
                        .background(Palette.page)
                        .clipShape(.rect(cornerRadius: Radius.card))
                        .overlay(RoundedRectangle(cornerRadius: Radius.card).strokeBorder(Palette.shadowRing))
                        .shadow(color: Palette.shadow, radius: Spacing.large, y: Spacing.xSmall)
                        .onKeyPress(.escape) {
                            isPresented = false
                            return .handled
                        }
                        .transition(.scale(scale: Motion.panelScale, anchor: .bottomTrailing).combined(with: .opacity))
                }
                FloatingAction(title, glyph: glyph, actions: [PageAction(title) { isPresented.toggle() }])
            }
            .padding(Layout.sectionGap)
            .motion(Motion.standard, value: isPresented)
        }
    }
}

extension View {
    /// Floats `FloatingAction` at the page's bottom right, the section gap in from its edges; none without actions.
    public func floatingAction(_ title: String, glyph: Glyph, actions: [PageAction]) -> some View {
        overlay(alignment: .bottomTrailing) {
            if !actions.isEmpty {
                FloatingAction(title, glyph: glyph, actions: actions).padding(Layout.sectionGap)
            }
        }
    }

    /// Floats `FloatingAction` at the page's bottom right; it opens and closes `panel` above itself, inline over the page.
    public func floatingPanel<Panel: View>(
        _ title: String, glyph: Glyph, isPresented: Binding<Bool>, @ViewBuilder panel: () -> Panel
    ) -> some View {
        modifier(FloatingPanel(title: title, glyph: glyph, isPresented: isPresented, panel: panel()))
    }
}

#Preview("Floating action", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewTall)) {
    @Previewable @State var open = true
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
        .floatingPanel("Ask", glyph: .mark, isPresented: $open) {
            Text(verbatim: "Ask about this document").frame(maxWidth: .infinity, maxHeight: .infinity)
        }
}
