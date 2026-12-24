import SwiftUI

/// A keyboard shortcut drawn as key caps (⌘ K), for menus, the palette and Settings › Shortcuts.
public struct KeyCaps: View {
    private let keys: [String]

    public init(_ keys: [String]) {
        self.keys = keys
    }

    public var body: some View {
        HStack(spacing: Spacing.hairline) {
            ForEach(Array(keys.enumerated()), id: \.offset) { _, key in
                Text(key)
                    .font(Typography.caption.monospaced())
                    .foregroundStyle(Palette.secondaryText)
                    .frame(minWidth: Layout.keyCapMinWidth)
                    .padding(.horizontal, Spacing.xSmall)
                    .padding(.vertical, Spacing.pixel)
                    .background(Palette.layer2, in: .rect(cornerRadius: Radius.keyCap))
            }
        }
        .accessibilityLabel(keys.joined(separator: " "))
    }
}

#Preview("Key caps") {
    VStack(alignment: .leading, spacing: Spacing.small) {
        KeyCaps(["⌘", "K"])
        KeyCaps(["⌥", "⇧", "R"])
        KeyCaps(["esc"])
    }
    .padding(Spacing.large)
    .background(Palette.sidebar)
}
