import SwiftUI

/// A page's floating action: its glyph (the Roci mark for Ask) in a raised circle at the page's bottom right. One action
/// runs from it, several open from it as a native menu; a corner panel (a mini chat) opens in its place.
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
        // A solid raised circle with a ring and a shadow, so it reads over any page, a white PDF as well as the app.
        glyph.view(style: .line, tint: Palette.primaryText, size: IconSize.large)
            .frame(width: Layout.floatingActionSize, height: Layout.floatingActionSize)
            .background(Palette.raised, in: .circle)
            .overlay(Circle().strokeBorder(Palette.shadowRing))
            .shadow(color: Palette.shadow, radius: Spacing.small, y: Spacing.hairline)
            .contentShape(.circle)
    }
}

/// The corner panel a floating action opens in its own place, as the old app's `PanelScreen`: a bar (its title, its
/// controls, ⌄ to put it away), then what it holds filling the rest (a chat). Esc puts it away too.
private struct FloatingPanel<Panel: View>: ViewModifier {
    let title: String
    let glyph: Glyph
    @Binding var isPresented: Bool
    let barTitle: String
    let closeLabel: String
    let barActions: [PageAction]
    let panel: Panel
    @State private var widthClass = WidthClass.regular

    func body(content: Content) -> some View {
        content.overlay(alignment: .bottomTrailing) {
            Group {
                if isPresented {
                    VStack(spacing: 0) {
                        bar
                        Divider()
                        panel.frame(maxWidth: .infinity, maxHeight: .infinity)
                    }
                    // As large as it may be, never more than the page it floats over.
                    .frame(maxWidth: Layout.floatingPanelWidth, maxHeight: Layout.floatingPanelHeight)
                    .measuresWidthClass($widthClass)
                    .background(Palette.page)
                    .clipShape(.rect(cornerRadius: Radius.card))
                    .overlay(RoundedRectangle(cornerRadius: Radius.card).strokeBorder(Palette.shadowRing))
                    .shadow(color: Palette.shadow, radius: Spacing.large, y: Spacing.xSmall)
                    .onKeyPress(.escape) {
                        isPresented = false
                        return .handled
                    }
                    .transition(.scale(scale: Motion.panelScale, anchor: .bottomTrailing).combined(with: .opacity))
                } else {
                    FloatingAction(title, glyph: glyph, actions: [PageAction(title) { isPresented = true }])
                        .transition(.opacity)
                }
            }
            .padding(Layout.sectionGap)
            .motion(Motion.standard, value: isPresented)
        }
    }

    private var bar: some View {
        HStack(spacing: Spacing.xSmall) {
            Text(barTitle)
                .font(Typography.section)
                .foregroundStyle(Palette.primaryText)
                .lineLimit(1)
                .truncationMode(.middle)
                .frame(maxWidth: .infinity, alignment: .leading)
            ForEach(barActions) { action in
                IconButton(action.systemImage ?? "", help: action.title, action: action.action)
            }
            IconButton("chevron.down", help: closeLabel) { isPresented = false }
        }
        // The title on the panel's gutter, as what it holds; ⌄ nearer the edge, its control's own inset making up the rest.
        .padding(.leading, widthClass.gutter)
        .padding(.trailing, Spacing.small)
        .frame(height: Layout.floatingPanelBar)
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

    /// Floats `FloatingAction` at the page's bottom right; it opens `panel` as a corner panel in its place, with a bar of
    /// `barTitle`, `barActions` (icon buttons) and ⌄ (`closeLabel`) to put it away.
    public func floatingPanel<Panel: View>(
        _ title: String, glyph: Glyph, isPresented: Binding<Bool>, barTitle: String, closeLabel: String,
        barActions: [PageAction] = [], @ViewBuilder panel: () -> Panel
    ) -> some View {
        modifier(
            FloatingPanel(
                title: title, glyph: glyph, isPresented: isPresented, barTitle: barTitle, closeLabel: closeLabel,
                barActions: barActions, panel: panel()))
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
        .floatingPanel(
            "Ask", glyph: .mark, isPresented: $open, barTitle: "Q3 plan.pdf", closeLabel: "Close",
            barActions: [PageAction("Open as full chat", systemImage: "arrow.up.left.and.arrow.down.right") {}]
        ) {
            Text(verbatim: "Ask about this document").frame(maxWidth: .infinity, maxHeight: .infinity)
        }
}
