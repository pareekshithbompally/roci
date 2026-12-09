import AppKit
import SwiftUI

/// A file's own actions, the same wherever a file shows (a reply's image, a Gallery tile, an image page's ⋯ menu).
public struct FileMenuItems: View {
    private let url: URL
    @Binding private var quickLook: URL?

    /// `quickLook`: set to the file to open it in Quick Look (the view shows `.quickLookPreview` on it).
    public init(url: URL, quickLook: Binding<URL?>) {
        self.url = url
        _quickLook = quickLook
    }

    public var body: some View {
        Button(String(localized: "Quick Look")) { quickLook = url }
        Divider()
        Button(String(localized: "Copy")) { Clipboard.copy(file: url) }
        ShareLink(item: url) { Text(String(localized: "Share…")) }
        Button(String(localized: "Show in Finder")) { NSWorkspace.shared.activateFileViewerSelecting([url]) }
    }
}

#Preview("File menu items", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    @Previewable @State var quickLook: URL?
    Menu("File") {
        FileMenuItems(url: URL(filePath: "/tmp/image.png"), quickLook: $quickLook)
    }
    .padding(Spacing.large)
}
