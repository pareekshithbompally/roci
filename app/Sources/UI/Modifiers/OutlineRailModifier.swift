import SwiftUI

/// Reads the page's `part`th part, for a heading picked before it was read, and says where it now starts.
public typealias OutlineReach = @MainActor (_ part: Int) async -> Outline.Heading.ID?

extension View {
    /// Marks a heading's place in its scroll view as `id`; `identified` when the view already carries that id (a row's).
    public func outlineAnchor(_ id: String?, identified: Bool = false) -> some View {
        modifier(OutlineAnchor(id: id, identified: identified))
    }

    /// The rail at this view's leading edge, vertically centred, when the outline is worth one and the margin fits it.
    public func outlineRail(
        _ outline: Outline, current: Outline.Heading.ID?, onSelect: @escaping (Outline.Heading.ID) -> Void
    ) -> some View {
        modifier(OutlineRailPlacement(outline: outline, current: current, onSelect: onSelect))
    }

    /// On a scroll view: the rail following its anchored headings; a click scrolls a heading to the top.
    public func outlineRail(
        _ outline: Outline, position: Binding<ScrollPosition>, reach: OutlineReach? = nil
    ) -> some View {
        modifier(ScrolledOutline(outline: outline, position: position, reach: reach))
    }
}

/// The headings on screen in a scroll view, reported only as they cross into or out of view (positions looped SwiftUI).
@Observable @MainActor final class OutlineVisibility {
    @ObservationIgnored private(set) var shown: Set<String> = []
    /// Bumped on each crossing, so the rail works out its current heading once per update.
    private(set) var revision = 0

    func report(_ id: String, isVisible: Bool) {
        if isVisible { shown.insert(id) } else { shown.remove(id) }
        revision += 1
    }
}

extension EnvironmentValues {
    /// Where a scroll view's outline anchors report crossing into and out of view (`outlineRail(_:position:)`).
    @Entry var outlineVisibility: OutlineVisibility?
}

private struct OutlineAnchor: ViewModifier {
    let id: String?
    let identified: Bool
    @Environment(\.outlineVisibility) private var visibility

    func body(content: Content) -> some View {
        if let id, identified {
            tracked(content, id)
        } else if let id {
            tracked(content.id(id), id)
        } else {
            content
        }
    }

    private func tracked(_ view: some View, _ id: String) -> some View {
        view.onScrollVisibilityChange(threshold: Self.shownShare) { visibility?.report(id, isVisible: $0) }
    }

    /// Any of a heading counts as on screen.
    private static let shownShare = 0.01
}

private struct OutlineRailPlacement: ViewModifier {
    let outline: Outline
    let current: Outline.Heading.ID?
    let onSelect: (Outline.Heading.ID) -> Void
    @State private var fits = false

    func body(content: Content) -> some View {
        content
            .onGeometryChange(for: Bool.self) {
                ($0.size.width - Layout.pageColumn) / 2 >= Layout.outlineRailWidth
            } action: {
                fits = $0
            }
            .overlay(alignment: .leading) {
                if outline.isWorthShowing, fits {
                    OutlineRail(outline, current: current, onSelect: onSelect).padding(.leading, Spacing.small)
                }
            }
    }
}

private struct ScrolledOutline: ViewModifier {
    let outline: Outline
    @Binding var position: ScrollPosition
    let reach: OutlineReach?
    @State private var current: Outline.Heading.ID?
    @State private var visibility = OutlineVisibility()
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func body(content: Content) -> some View {
        content
            .environment(\.outlineVisibility, visibility)
            .onChange(of: visibility.revision) { follow() }
            .onChange(of: outline.headings.count) { follow() }
            .outlineRail(outline, current: current, onSelect: pick)
    }

    private func pick(_ id: Outline.Heading.ID) {
        guard let reach, let part = outline.headings.first(where: { $0.id == id })?.unread else { return select(id) }
        Task {
            guard let ready = await reach(part) else { return }
            // Rows just read are laid out first.
            await Task.yield()
            select(ready)
        }
    }

    /// Moves to the heading being read; with none, the last one stays.
    private func follow() {
        guard let now = outline.current(shown: visibility.shown) else { return }
        if now != current { current = now }
    }

    /// Scrolls a heading to the top; one not laid out yet (in a reply further off) is reached through its anchor first.
    private func select(_ id: Outline.Heading.ID) {
        let animation = Motion.animation(Motion.standard, reduceMotion: reduceMotion)
        guard !visibility.shown.contains(id), let anchor = Outline.anchor(of: id) else {
            withAnimation(animation) { position.scrollTo(id: id, anchor: .top) }
            return
        }
        position.scrollTo(id: anchor, anchor: .top)
        Task { @MainActor in
            await Task.yield()
            withAnimation(animation) { position.scrollTo(id: id, anchor: .top) }
        }
    }
}
