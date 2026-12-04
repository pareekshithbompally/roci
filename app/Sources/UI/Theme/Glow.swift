import SwiftUI

/// The landing glow's art direction (the old app's LandingGlow): a copper wash (the halo's body), an amber companion a
/// little right, and a warm core behind the mark, each drifting on its own slow orbit.
public enum Glow {
    public struct Layer: Sendable {
        public let color: Color
        public let opacity: Double
        public let size: CGSize
        public let offset: CGSize
        /// Seconds per orbit, and its radius.
        public let period: Double
        public let radius: CGFloat
    }

    public static let layers = [
        Layer(
            color: Palette.glowWash, opacity: 0.16, size: CGSize(width: 208, height: 192), offset: .zero, period: 23,
            radius: 14),
        Layer(
            color: Palette.glowCompanion, opacity: 0.16, size: CGSize(width: 128, height: 112),
            offset: CGSize(width: 35, height: -6), period: 17, radius: 18),
        Layer(
            color: Palette.glowCore, opacity: 0.2, size: CGSize(width: 112, height: 96),
            offset: CGSize(width: -21, height: -21), period: 13, radius: 10),
    ]
    /// Light mode needs a stronger tint to show on white.
    public static let lightModeStrength = 1.6
    /// The orbit is an ellipse: its vertical reach and rate relative to the horizontal.
    public static let verticalReach: CGFloat = 0.7
    public static let verticalRate = 0.8
    /// The glow redraws at most this often (it moves slowly).
    public static let frameRate = 30.0
}
