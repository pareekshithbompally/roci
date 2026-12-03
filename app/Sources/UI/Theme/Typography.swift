import SwiftUI

/// Text styles, at the old app's macOS sizes: replies read at 14 on a 22 line, controls at 13, asides at 12.
public enum Typography {
    public static let greeting = Font.system(size: 26, weight: .semibold)
    public static let largeTitle = Font.system(size: 26, weight: .semibold)
    public static let title = Font.system(size: 17, weight: .semibold)
    public static let heading = Font.system(size: 15, weight: .semibold)
    /// A reply's text size, for what draws text itself (formulas).
    public static let proseSize: CGFloat = 14
    /// A display formula's size.
    public static let displayMathSize: CGFloat = 17
    /// A reply's text and the composer's.
    public static let prose = Font.system(size: proseSize)
    /// Extra space between a reply's lines: 22-point lines for 14-point text.
    public static let proseLineSpacing: CGFloat = 5
    /// Extra space between the lines of an aside (thinking): 12-point text at about 1.45.
    public static let asideLineSpacing: CGFloat = 5
    public static let body = Font.system(size: 13)
    public static let callout = Font.system(size: 12)
    public static let caption = Font.system(size: 11)
    public static let monospaced = Font.system(size: 12.5, design: .monospaced)
    public static let monospacedDigits = Font.system(size: 13).monospacedDigit()
}
