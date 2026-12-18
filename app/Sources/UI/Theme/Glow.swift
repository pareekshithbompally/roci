import SwiftUI

/// The landing glow's art direction: a copper wash, an amber companion a little right.
public enum Glow {
    public struct Layer: Sendable {
        public let color: Color
        public let opacity: Double
        public let size: CGSize
        public let offset: CGSize
    }

    public static let layers = [
        Layer(color: Palette.glowWash, opacity: 0.16, size: CGSize(width: 208, height: 192), offset: .zero),
        Layer(
            color: Palette.glowCompanion, opacity: 0.16, size: CGSize(width: 128, height: 112),
            offset: CGSize(width: 35, height: -6)),
        Layer(
            color: Palette.glowCore, opacity: 0.2, size: CGSize(width: 112, height: 96),
            offset: CGSize(width: -21, height: -21)),
    ]
    /// Light mode needs a stronger tint to show on white.
    public static let lightModeStrength = 1.6
}
