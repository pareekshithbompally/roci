import SwiftUI

/// The ground of an iPhone row's icon, a white symbol on it: one thing has one colour wherever it shows.
public enum TileColor: CaseIterable, Sendable {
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

    public var ground: Color {
        switch self {
        case .copper: Palette.glowCore
        case .blue: Palette.categories[0]
        case .pink: Palette.categories[4]
        case .violet: Palette.categories[6]
        case .teal: Palette.swipePlain
        }
    }
}
