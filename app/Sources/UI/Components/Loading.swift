import SwiftUI

/// What a loading surface shows now (docs/UI.md §6): nothing for `Motion.placeholderDelay`, then its placeholders for
/// at least `Motion.placeholderMinimum`, then its content; one crossfade per change, owned by `LoadingGate`.
public enum LoadingShow: Equatable, Sendable {
    case nothing, placeholder, content
}

extension EnvironmentValues {
    /// How long a page's first load shows nothing: none where the shell has already held the page (`Motion.pageHold`).
    @Entry public var pageLoadDelay = Motion.placeholderDelay
}

/// The one owner of a first load's timing: it hands `content` the placeholder or the content (never `.nothing`, which it
/// draws itself) and crossfades each change once. A group, not a stack, so rows stay their parent's (lazy stays lazy).
public struct LoadingGate<Content: View>: View {
    private let isLoading: Bool
    private let delay: Duration
    private let content: (LoadingShow) -> Content
    /// The placeholders are showing (the delay passed); they stay until the minimum has passed too.
    @State private var shownSince: ContinuousClock.Instant?

    /// `delay`: how long it shows nothing; a page passes its `pageLoadDelay`.
    public init(
        isLoading: Bool, delay: Duration = Motion.placeholderDelay,
        @ViewBuilder content: @escaping (LoadingShow) -> Content
    ) {
        self.isLoading = isLoading
        self.delay = delay
        self.content = content
    }

    private var show: LoadingShow {
        if shownSince != nil { return .placeholder }
        return isLoading ? .nothing : .content
    }

    public var body: some View {
        Group {
            // Nothing yet: a host with no size, so the timing below runs before there is anything to show.
            if show == .nothing { Color.clear.frame(width: .zero, height: .zero) } else { content(show) }
        }
        .transition(.opacity)
        .motion(Motion.standard, value: show)
        // On each child of the group, all with the same id; each is idempotent, so they agree.
        .task(id: isLoading) {
            do {
                if isLoading {
                    try await Task.sleep(for: delay)
                    if shownSince == nil { shownSince = .now }
                } else if let since = shownSince {
                    try await Task.sleep(until: since + Motion.placeholderMinimum)
                    shownSince = nil
                }
            } catch {
                // Cancelled by the next change of `isLoading`, whose own run decides.
            }
        }
    }
}

/// Settings rows standing in for a settings page or list that is loading: a row's shape, redacted, shimmering inline,
/// inert.
public struct SettingsPlaceholderRows: View {
    private let count: Int

    public init(count: Int = Layout.placeholderSectionRows) {
        self.count = count
    }

    public var body: some View {
        ForEach(0..<count, id: \.self) { _ in
            SettingsRow(Self.sample, glyph: .symbol("circle")) { Text(Self.sample) }
        }
        .redacted(reason: .placeholder)
        .shimmering()
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }

    /// The text the bars take their shape from; never shown.
    private static let sample = "Placeholder"
}

#Preview("Loading", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    SettingsSection("A list loading") { SettingsPlaceholderRows() }
        .padding(Spacing.large)
        .background(Palette.page)
}
