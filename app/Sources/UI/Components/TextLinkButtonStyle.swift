import SwiftUI

/// The one look of words that act as a link: the accent, a little heavier than the text beside them, dimmed under the pointer.
public struct TextLinkButtonStyle: ButtonStyle {
    public init() {}

    public func makeBody(configuration: Configuration) -> some View {
        TextLinkLabel(label: configuration.label, isPressed: configuration.isPressed)
    }

    private struct TextLinkLabel<Label: View>: View {
        let label: Label
        let isPressed: Bool
        @State private var isHovered = false
        @Environment(\.isEnabled) private var isEnabled

        var body: some View {
            label
                .fontWeight(Typography.mediumWeight)
                .foregroundStyle(isEnabled ? Palette.accent : Palette.tertiaryText)
                .opacity(isEnabled && (isHovered || isPressed) ? Palette.hoverDim : 1)
                .contentShape(.rect)
                .onHover { isHovered = $0 }
        }
    }
}

extension ButtonStyle where Self == TextLinkButtonStyle {
    public static var textLink: TextLinkButtonStyle { TextLinkButtonStyle() }
}

/// What ends a section that shows only its first rows: "Show All 24", with a › when it opens another page or tab.
public struct ShowAllLink: View {
    private let count: Int
    private let opensPage: Bool
    private let action: () -> Void

    public init(_ count: Int, opensPage: Bool = false, action: @escaping () -> Void) {
        self.count = count
        self.opensPage = opensPage
        self.action = action
    }

    public var body: some View {
        Button(action: action) {
            HStack(spacing: Spacing.xSmall) {
                Text("Show All \(count)")
                if opensPage {
                    Image(systemName: "chevron.right").font(Typography.caption).accessibilityHidden(true)
                }
            }
            .font(Typography.body)
        }
        .buttonStyle(.textLink)
        .padding(.top, Spacing.xSmall)
        .frame(maxWidth: .infinity, alignment: .trailing)
    }
}

#Preview("Text links") {
    VStack(alignment: .leading, spacing: Spacing.medium) {
        Button("Show") {}
        Button("4:31") {}.font(Typography.figure)
        Button("4:31") {}.font(Typography.figure).disabled(true)
        ShowAllLink(24) {}
        ShowAllLink(12, opensPage: true) {}
    }
    .buttonStyle(.textLink)
    .padding(Spacing.large)
    .background(Palette.page)
}
