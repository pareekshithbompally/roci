import SwiftUI

/// How wide a page's content runs.
public enum PageWidth: Sendable {
    /// What is read: a meeting, a document.
    case reading
    /// The sidebar's screens and pages of sections: lists, grids, the Overview, a person, a routine.
    case wide

    var column: CGFloat {
        switch self {
        case .reading: Layout.pageColumn
        case .wide: Layout.pageWideColumn
        }
    }
}
