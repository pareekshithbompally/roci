import SwiftUI

/// A screen's action, for its list header (`ListPage`) or its floating button (`FloatingAction`): its words, an
/// optional SF Symbol, and what it does.
public struct PageAction: Identifiable {
    public let title: String
    public let systemImage: String?
    public let action: () -> Void

    public init(_ title: String, systemImage: String? = nil, action: @escaping () -> Void) {
        self.title = title
        self.systemImage = systemImage
        self.action = action
    }

    public var id: String { title }

    /// The action as a native button's label.
    @ViewBuilder var label: some View {
        if let systemImage { Label(title, systemImage: systemImage) } else { Text(title) }
    }
}
