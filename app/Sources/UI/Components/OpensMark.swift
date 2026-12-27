import SwiftUI

/// The chevron of a row that opens something and isn't a `NavigationLink`, which draws its own.
public struct OpensMark: View {
    public init() {}

    public var body: some View {
        Image(systemName: "chevron.right")
            .font(Typography.caption)
            .foregroundStyle(Palette.tertiaryText)
            .accessibilityHidden(true)
    }
}
