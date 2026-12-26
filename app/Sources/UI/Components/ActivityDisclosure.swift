import SwiftUI

/// A reply's work as one secondary line: glyph, title (shimmering while it runs), facts; a new step rolls its words in.
public struct ActivityLabel<Meta: View>: View {
    private let title: String
    private let glyph: Glyph?
    private let running: Bool
    private let lines: Int
    private let meta: Meta

    /// `lines`: how many its title may take.
    public init(
        _ title: String, glyph: Glyph?, running: Bool = false, lines: Int = 1, @ViewBuilder meta: () -> Meta
    ) {
        self.title = title
        self.glyph = glyph
        self.running = running
        self.lines = lines
        self.meta = meta()
    }

    public var body: some View {
        HStack(spacing: Spacing.small) {
            glyph?.view(style: .line, tint: Palette.tertiaryText)
                .contentTransition(.symbolEffect(.replace))
            Rolling(title) {
                if running {
                    ShimmerText(title).transition(.opacity)
                } else {
                    Text(title).foregroundStyle(Palette.secondaryText).transition(.opacity)
                }
            }
            .lineLimit(lines)
            .truncationMode(.tail)
            .layoutPriority(1)
            Spacer(minLength: 0)
            // Facts keep their width (only the title truncates), their digits even so a running time doesn't jitter.
            meta
                .font(Typography.caption.monospacedDigit())
                .foregroundStyle(Palette.tertiaryText)
                .lineLimit(1)
                .fixedSize()
                .transition(.opacity)
        }
        .font(Typography.callout)
        // The symbol and facts follow a new step, and finishing settles the shimmer: a quick cross-fade in place.
        .motion(Motion.quick, value: title)
        .motion(Motion.quick, value: running)
    }
}

extension ActivityLabel where Meta == EmptyView {
    public init(_ title: String, glyph: Glyph?, running: Bool = false) {
        self.init(title, glyph: glyph, running: running) { EmptyView() }
    }
}

/// How a `DisclosureGroup` of a reply's work opens: a click anywhere on its line, the content sliding open under it.
public struct ActivityDisclosureStyle: DisclosureGroupStyle {
    public enum Variant: Sendable {
        /// Flush with the reply's text: no chevron, a slight dim on hover (a lone step, a folded run's line).
        case inline
        /// A row inside a run: a chevron that turns, a hover ground, the content indented under the title.
        case row
    }

    private let variant: Variant

    public init(_ variant: Variant) {
        self.variant = variant
    }

    public func makeBody(configuration: Configuration) -> some View {
        ActivityDisclosure(configuration: configuration, variant: variant)
    }
}

private struct ActivityDisclosure: View {
    let configuration: DisclosureGroupStyleConfiguration
    let variant: ActivityDisclosureStyle.Variant
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var isHovered = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            header
            if configuration.isExpanded {
                configuration.content
                    .padding(.top, Spacing.xSmall)
                    .padding(.bottom, Spacing.small)
                    .padding(.leading, variant == .row ? IconSize.rowGlyph + Spacing.small : 0)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    // Held in place under its header: the clipped block reveals it top-down as it grows.
                    .transition(.opacity)
            }
        }
        .clipped()
    }

    private var header: some View {
        Button {
            withAnimation(Motion.animation(Motion.disclosure, reduceMotion: reduceMotion)) {
                configuration.isExpanded.toggle()
            }
        } label: {
            HStack(spacing: Spacing.small) {
                if variant == .row {
                    Image(systemName: "chevron.right")
                        .font(Typography.caption)
                        .fontWeight(SymbolWeight.control)
                        .foregroundStyle(Palette.tertiaryText)
                        .rotationEffect(.degrees(configuration.isExpanded ? 90 : 0))
                }
                configuration.label
            }
            .padding(.horizontal, variant == .row ? Spacing.snug : 0)
            .padding(.vertical, Spacing.hairline)
            .frame(minHeight: Control.small)
            .background(variant == .row && isHovered ? Palette.fill : .clear, in: .rect(cornerRadius: Radius.small))
            .opacity(variant == .inline && isHovered ? Palette.hoverDim : 1)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .onHover { isHovered = $0 }
        .accessibilityValue(configuration.isExpanded ? String(localized: "Expanded") : String(localized: "Collapsed"))
    }
}

#Preview("Activity disclosure", traits: .fixedLayout(width: Layout.chatColumn, height: Layout.previewShort)) {
    VStack(alignment: .leading, spacing: Spacing.small) {
        DisclosureGroup(isExpanded: .constant(false)) {
            Text("Hidden")
        } label: {
            ActivityLabel("Thought · Used 2 tools", glyph: .symbol("square.3.layers.3d")) { Text("1.2s") }
        }
        .disclosureGroupStyle(ActivityDisclosureStyle(.inline))
        DisclosureGroup(isExpanded: .constant(true)) {
            Text("Comparing the two meetings’ decisions.").font(Typography.callout)
                .foregroundStyle(Palette.secondaryText)
        } label: {
            ActivityLabel("Thought", glyph: .symbol("lightbulb"))
        }
        .disclosureGroupStyle(ActivityDisclosureStyle(.row))
        DisclosureGroup(isExpanded: .constant(false)) {
            EmptyView()
        } label: {
            ActivityLabel("Searching meetings for “launch”", glyph: .symbol("magnifyingglass"), running: true)
        }
        .disclosureGroupStyle(ActivityDisclosureStyle(.row))
    }
    .motionStill(true)
    .padding(Spacing.large)
    .background(Palette.page)
}
