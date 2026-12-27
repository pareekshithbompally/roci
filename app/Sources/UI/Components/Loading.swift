import SwiftUI

/// What a loading surface shows now: nothing for a moment, then its placeholders, then its content.
public enum LoadingShow: Equatable, Sendable {
    case nothing, placeholder, content
}

extension EnvironmentValues {
    /// How long a page's first load shows nothing: none where the shell has already held the page (`Motion.pageHold`).
    @Entry public var pageLoadDelay = Motion.placeholderDelay
}

/// When a first load's placeholders come and go. One timer: a change of the load ends the one before it.
@Observable @MainActor
private final class LoadingTimer {
    /// The placeholders show since then; they stay `Motion.placeholderMinimum`, however soon the load ends.
    private(set) var shownSince: ContinuousClock.Instant?
    @ObservationIgnored private var isLoading: Bool?
    @ObservationIgnored private var running: Task<Void, Never>?

    func follow(_ isLoading: Bool, delay: Duration) {
        guard isLoading != self.isLoading else { return }
        self.isLoading = isLoading
        running?.cancel()
        // Loading with its placeholders up, or loaded with none: it already shows what it should.
        guard isLoading == (shownSince == nil) else { return }
        let end = isLoading ? .now + delay : (shownSince ?? .now) + Motion.placeholderMinimum
        running = Task {
            try? await Task.sleep(until: end)
            guard !Task.isCancelled else { return }
            shownSince = isLoading ? .now : nil
        }
    }
}

/// The one owner of a first load's timing: it hands `content` the placeholder or the content, crossfading once.
public struct LoadingGate<Content: View>: View {
    private let isLoading: Bool
    private let delay: Duration
    private let content: (LoadingShow) -> Content
    @State private var timer = LoadingTimer()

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
        if timer.shownSince != nil { return .placeholder }
        return isLoading ? .nothing : .content
    }

    public var body: some View {
        Group {
            // Nothing yet: a host with no size, so the load is followed before there is anything to show.
            if show == .nothing { Color.clear.frame(width: .zero, height: .zero) } else { content(show) }
        }
        .transition(.opacity)
        .motion(Motion.standard, value: show)
        // On each child of the group; they all tell the one timer.
        .onChange(of: isLoading, initial: true) { timer.follow(isLoading, delay: delay) }
    }
}

/// Settings rows standing in for a settings page or list that is loading.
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
