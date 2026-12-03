import SwiftUI

/// A sidebar row's label: a thin grey symbol and the title, never tinted with the accent.
public struct SidebarLabel: View {
    private let title: String
    private let systemImage: String?
    private let tint: Color

    public init(_ title: String, systemImage: String?, tint: Color = Palette.secondaryText) {
        self.title = title
        self.systemImage = systemImage
        self.tint = tint
    }

    public var body: some View {
        HStack(spacing: Spacing.small) {
            // The icon column is kept for rows without one, so every title lines up.
            Image(systemName: systemImage ?? "circle")
                .symbolRenderingMode(.monochrome)
                .fontWeight(.light)
                .foregroundStyle(tint)
                .frame(width: Layout.iconColumn)
                .opacity(systemImage == nil ? 0 : 1)
            Text(title).lineLimit(1)
        }
        .font(Typography.body)
    }
}
