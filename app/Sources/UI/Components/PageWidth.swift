import SwiftUI

/// How wide a page's content runs.
public enum PageWidth: Sendable {
    /// Text: lists, documents, an item page.
    case reading
    /// Grids: images, files.
    case wide
    /// A list page (`ListPage`): the whole width, under its header.
    case full
}
