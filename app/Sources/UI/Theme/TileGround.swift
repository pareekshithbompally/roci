import SwiftUI

/// The ground of an iPhone row's icon, a white symbol on it: one thing has one colour wherever it shows.
public enum TileGround: CaseIterable, Sendable {
    /// Dictation.
    case copper
    /// The network.
    case blue
    /// The microphone.
    case pink
    /// The keyboard.
    case violet
    /// What waits to be sent.
    case teal

    public var color: Color {
        switch self {
        case .copper: Palette.glowCore
        case .blue: Palette.categories[0]
        case .pink: Palette.categories[4]
        case .violet: Palette.categories[6]
        case .teal: Palette.swipePlain
        }
    }
}
