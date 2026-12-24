import SwiftUI

/// The dot ground's art direction (`dotGround`): a fine grid with a copper glow that drifts after the pointer, its trail cooling.
public enum Dots {
    /// From one dot's centre to the next, across and down.
    public static let pitch: CGFloat = 12
    /// A dot's width at rest, and fully lit.
    public static let size: CGFloat = 1.5
    public static let litSize: CGFloat = 2.25
    /// How far from the glow's centre dots are lit, fading to none at this distance.
    public static let reach: CGFloat = 60
    /// The glow's weight: a soft spring to the pointer, a touch past it before it rests.
    static let drift = Spring(response: 0.45, dampingRatio: 0.78)
    /// How fast a dot lights as the glow reaches it, and cools once it has gone (time constants, s).
    static let warming: Double = 0.05
    static let cooling: Double = 0.38
    /// The longest step a frame takes, so a stall never flings the glow, s.
    static let longestStep: Double = 1.0 / 30
    /// Less heat, or less distance and speed, than this is none: the glow is at rest and stops drawing.
    static let restingHeat: Double = 0.01
    static let restingMotion: CGFloat = 0.5
}
