import SwiftUI

/// The dot ground's art direction (`dotGround`): a fine grid, lit in copper round the pointer.
public enum Dots {
    /// From one dot's centre to the next, across and down.
    public static let pitch: CGFloat = 12
    /// A dot's width.
    public static let size: CGFloat = 1.5
    /// How far from the pointer dots are lit, fading to none at this distance.
    public static let reach: CGFloat = 56
}
