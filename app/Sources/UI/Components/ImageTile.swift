import SwiftUI

/// An image as a rounded tile: square and cropped to fill (a grid), or in its own shape (a reply); hover and selection.
public struct ImageTile: View {
    public enum Shape: Sendable {
        /// Cropped to a square (Gallery's grid).
        case square
        /// Its own proportions, as wide as it is given (an image in a reply).
        case natural
    }

    private let url: URL?
    private let label: String
    private let shape: Shape
    private let isSelected: Bool
    @State private var image: PlatformImage?
    @Environment(\.bringFile) private var bringFile
    @State private var isHovered = false

    /// `url`: the file (its written preview when it has one); nil or unreadable shows the placeholder fill.
    public init(url: URL?, label: String, shape: Shape = .square, isSelected: Bool = false) {
        self.url = url
        self.label = label
        self.shape = shape
        self.isSelected = isSelected
    }

    public var body: some View {
        picture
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
                await bringFile(url)
                image = await Thumbnails.shared.image(of: url, side: side)
            }
            .accessibilityElement()
            .accessibilityLabel(label)
            .accessibilityAddTraits(isSelected ? [.isImage, .isSelected] : .isImage)
    }

    @ViewBuilder private var picture: some View {
        switch (shape, image) {
        case (.natural, let image?):
            Image(platform: image).resizable().scaledToFit()
        case (.square, let image?):
            Palette.fill.aspectRatio(1, contentMode: .fit)
                .overlay { Image(platform: image).resizable().scaledToFill() }
        case (_, nil):
            Palette.fill.aspectRatio(1, contentMode: .fit)
        }
    }

    /// The side it's drawn at: twice its largest size, for a sharp picture on a Retina screen.
    private var side: CGFloat {
        2 * (shape == .square ? Layout.tileMinWidth : Layout.replyImageWidth)
    }
}

#Preview("Image tiles", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    HStack(spacing: Spacing.small) {
        ImageTile(url: nil, label: "An image")
        ImageTile(url: nil, label: "The selected image", isSelected: true)
        ImageTile(url: nil, label: "An image in a reply", shape: .natural)
    }
    .padding(Spacing.large)
}
