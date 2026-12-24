import SwiftUI

/// How wide a page's content runs.
public enum PageWidth: Sendable {
    /// Item pages: a meeting, a person, a routine, a document.
    case reading
    /// The sidebar's screens: lists, grids, the Overview.
    case wide
}
