import SwiftUI

/// A step that is done, or the one chosen, at a row's end.
public struct DoneMark: View {
    private let label: String

    public init(_ label: String) {
        self.label = label
    }

    public var body: some View {
        Image(systemName: "checkmark")
            .font(Typography.section)
            .foregroundStyle(Palette.success)
            .accessibilityLabel(label)
    }
}
