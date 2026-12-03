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
                    .frame(minWidth: 18)
                    .padding(.horizontal, Spacing.xSmall)
                    .padding(.vertical, 1)
                    .background(Palette.fill, in: .rect(cornerRadius: Radius.small / 1.5))
            }
        }
        .accessibilityLabel(keys.joined(separator: " "))
    }
}
