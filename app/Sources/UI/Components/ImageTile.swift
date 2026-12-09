import SwiftUI

/// One image in a grid (Gallery): square, the picture cropped to fill, rounded; hover and selection as a row's.
public struct ImageTile: View {
    private let url: URL?
    private let label: String
    private let isSelected: Bool
    @State private var image: NSImage?
    @State private var isHovered = false

    /// `url`: the file (its written preview when it has one); nil or unreadable shows the placeholder fill.
    public init(url: URL?, label: String, isSelected: Bool = false) {
        self.url = url
        self.label = label
        self.isSelected = isSelected
    }

    public var body: some View {
        Palette.fill
            .aspectRatio(1, contentMode: .fit)
            .overlay {
                if let image { Image(nsImage: image).resizable().scaledToFill() }
            }
            .overlay { if isHovered { Palette.fill } }
            .clipShape(.rect(cornerRadius: Radius.medium))
            .overlay {
                RoundedRectangle(cornerRadius: Radius.medium)
                    .strokeBorder(
                        isSelected ? Palette.accent : Palette.hairline,
                        lineWidth: isSelected ? Spacing.hairline : Spacing.pixel)
            }
            .contentShape(.rect)
            .onHover { isHovered = $0 }
            .task(id: url) {
                guard let url else { return }
                image = await Thumbnails.shared.image(of: url, side: Layout.tileMinWidth * 2)
            }
            .accessibilityElement()
            .accessibilityLabel(label)
            .accessibilityAddTraits(isSelected ? [.isImage, .isSelected] : .isImage)
    }
}

#Preview("Image tiles", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    HStack(spacing: Spacing.small) {
        ImageTile(url: nil, label: "An image")
        ImageTile(url: nil, label: "The selected image", isSelected: true)
    }
    .padding(Spacing.large)
}
