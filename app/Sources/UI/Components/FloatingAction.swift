import AppKit
import SwiftUI

/// A page's floating action (design-system §7): a white glyph on a copper circle; one action, or a menu opening above.
public struct FloatingAction: View {
    private let title: String
    private let glyph: Glyph
    private let actions: [PageAction]
    @State private var anchor = AnchoredView()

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
            Button {
                if let view = anchor.view { UpwardMenu.open(actions, above: view) }
            } label: {
                circle
            }
            .buttonStyle(.plain)
            .background(ViewAnchor(anchor: anchor))
            .help(title)
            .accessibilityLabel(Text(title))
        }
    }

    private var circle: some View {
        // The accent fill and a shadow, so it reads over any page, a white PDF as well as the app.
        glyph.view(style: .solid, tint: Palette.onAccent, size: IconSize.large)
            .frame(width: Layout.floatingActionSize, height: Layout.floatingActionSize)
            .background(Palette.copper, in: .circle)
            .shadow(color: Palette.shadow, radius: Spacing.small, y: Spacing.hairline)
            .contentShape(.circle)
    }
}

/// The corner panels a floating action opens in its place: the open one's bar (title, ⌄), then what it holds; Esc closes.
/// With a page's bottom bar (a meeting's player), the bar sits centred in the page column and the action in the page's
/// corner on the bar's line; its panels open above it.
private struct FloatingPanels<ID: Hashable, Panel: View>: ViewModifier {
    let title: String
    let glyph: Glyph
    let items: [FloatingItem<ID>]
    @Binding var open: ID?
    let closeLabel: String
    /// The page's bottom bar the action ends, if it has one.
    let bottomBar: AnyView?
    let panel: (ID) -> Panel
    @State private var widthClass = WidthClass.regular

    func body(content: Content) -> some View {
        if let bottomBar {
            VStack(spacing: .zero) {
                // Over the page, never over the bar: the open panel in the corner, above the action.
                content.overlay(alignment: .bottomTrailing) {
                    openPanel
                        .padding(.horizontal, Layout.sectionGap)
                        .padding(.bottom, Spacing.medium)
                        .motion(Motion.standard, value: open)
                }
                HStack(spacing: Spacing.medium) {
                    // As wide as the action, so the bar stays centred on the page and never runs under the action.
                    Color.clear.frame(width: Layout.floatingActionSize)
                    bottomBar.frame(maxWidth: Layout.pageColumn).frame(maxWidth: .infinity)
                    action
                }
                .padding(.horizontal, Layout.sectionGap)
                .padding(.vertical, Spacing.medium)
            }
        } else {
            content.overlay(alignment: .bottomTrailing) {
                Group {
                    if open == nil { action.transition(.opacity) } else { openPanel }
                }
                .padding(Layout.sectionGap)
                .motion(Motion.standard, value: open)
            }
        }
    }

    /// The action: one item opens its panel, more open a menu of them.
    private var action: some View {
        FloatingAction(
            title, glyph: glyph,
            actions: items.map { item in
                PageAction(item.title, glyph: item.glyph) { open = item.id }
            }
        )
    }

    /// The open panel, grown from the action's corner; nothing while none is open.
    @ViewBuilder private var openPanel: some View {
        if let id = open, let item = items.first(where: { $0.id == id }) {
            VStack(spacing: 0) {
                bar(item)
                Divider()
                panel(id).frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            // As large as it may be, never more than the page it floats over.
            .frame(maxWidth: Layout.floatingPanelWidth, maxHeight: Layout.floatingPanelHeight)
            .measuresWidthClass($widthClass)
            .background(Palette.page)
            .clipShape(.rect(cornerRadius: Radius.card))
            .overlay(RoundedRectangle(cornerRadius: Radius.card).strokeBorder(Palette.shadowRing))
            .shadow(color: Palette.shadow, radius: Spacing.large, y: Spacing.xSmall)
            .onKeyPress(.escape) {
                open = nil
                return .handled
            }
            .transition(.scale(scale: Motion.panelScale, anchor: .bottomTrailing).combined(with: .opacity))
        }
    }

    private func bar(_ item: FloatingItem<ID>) -> some View {
        HStack(spacing: Spacing.xSmall) {
            Text(item.barTitle)
                .font(Typography.section)
                .foregroundStyle(Palette.primaryText)
                .lineLimit(1)
                .truncationMode(.middle)
                .frame(maxWidth: .infinity, alignment: .leading)
            if let action = item.barAction { IconButton(action.systemImage, help: action.help, action: action.action) }
            IconButton("chevron.down", help: closeLabel) { open = nil }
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

    /// Floats `FloatingAction` at the page's bottom right; it opens `panel` as a corner panel titled `barTitle`.
    public func floatingPanel<Panel: View>(
        _ title: String, glyph: Glyph, isPresented: Binding<Bool>, barTitle: String, barAction: PanelBarAction? = nil,
        closeLabel: String, @ViewBuilder panel: () -> Panel
    ) -> some View {
        let content = panel()
        return modifier(
            FloatingPanels(
                title: title, glyph: glyph,
                items: [FloatingItem(true, title: title, glyph: glyph, barTitle: barTitle, barAction: barAction)],
                open: Binding(
                    get: { isPresented.wrappedValue ? true : nil }, set: { isPresented.wrappedValue = $0 != nil }),
                closeLabel: closeLabel, bottomBar: nil, panel: { _ in content }))
    }

    /// Floats `FloatingAction` at the page's bottom right as a menu of `items`; each opens its corner panel in its place.
    /// Given the page's bottom `bar`, the action ends that bar instead, and the panels open above it.
    public func floatingPanels<ID: Hashable, Panel: View>(
        _ title: String, glyph: Glyph, items: [FloatingItem<ID>], open: Binding<ID?>, closeLabel: String,
        bar: AnyView? = nil, @ViewBuilder panel: @escaping (ID) -> Panel
    ) -> some View {
        modifier(
            FloatingPanels(
                title: title, glyph: glyph, items: items, open: open, closeLabel: closeLabel, bottomBar: bar,
                panel: panel))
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
            "Ask", glyph: .mark, isPresented: $open, barTitle: "Q3 plan.pdf", closeLabel: "Close"
        ) {
            Text(verbatim: "Ask about this document").frame(maxWidth: .infinity, maxHeight: .infinity)
        }
}
