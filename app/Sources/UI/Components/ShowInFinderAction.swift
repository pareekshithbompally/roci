#if os(macOS)
    import AppKit
    import SwiftUI

    /// Show in Finder, one of a file's actions wherever it shows.
    public struct ShowInFinderAction: View {
        public static let title = String(localized: "Show in Finder")
        private let url: URL

        public init(url: URL) {
            self.url = url
        }

        public var body: some View {
            ItemAction(Self.title, systemImage: "folder") {
                NSWorkspace.shared.activateFileViewerSelecting([url])
            }
        }
    }

    #Preview("Show in Finder action") {
        ShowInFinderAction(url: URL(filePath: "/tmp/image.png")).padding(Spacing.large)
    }
#endif
