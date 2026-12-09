import SwiftUI

/// What a floating action's menu offers: an entry that opens its corner panel, with the panel's bar title.
public struct FloatingItem<ID: Hashable>: Identifiable {
    public let id: ID
    let title: String
    let systemImage: String
    let barTitle: String

    public init(_ id: ID, title: String, systemImage: String, barTitle: String) {
        self.id = id
        self.title = title
        self.systemImage = systemImage
        self.barTitle = barTitle
    }
}
