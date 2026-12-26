import SwiftUI

/// A file's own actions, the same wherever a file shows (a reply's image, a Gallery tile, an image page's ⋯ menu).
public struct FileMenuItems: View {
    public static let share = String(localized: "Share…")

    private let url: URL
    @Binding private var quickLook: URL?

    /// `quickLook`: set to the file to open it in Quick Look (the view shows `.quickLookPreview` on it).
    public init(url: URL, quickLook: Binding<URL?>) {
        self.url = url
        _quickLook = quickLook
    }

    public var body: some View {
        ItemAction(String(localized: "Quick Look"), systemImage: "eye") { quickLook = url }
        ItemAction(String(localized: "Copy"), systemImage: CopyButton.symbol) { Clipboard.copy(file: url) }
        ShareLink(item: url) { Label(Self.share, systemImage: "square.and.arrow.up") }.systemIcons()
        #if os(macOS)
            ShowInFinderAction(url: url)
        #endif
    }
}

#Preview("File menu items", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    @Previewable @State var quickLook: URL?
    Menu("File") {
        FileMenuItems(url: URL(filePath: "/tmp/image.png"), quickLook: $quickLook)
    }
    .padding(Spacing.large)
}
