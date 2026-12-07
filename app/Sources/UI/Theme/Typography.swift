import SwiftUI

/// Text styles: the old app's macOS scale (docs/design-system.md §3). Line spacing is the extra space that brings a
/// style to its line height.
public enum Typography {
    public static let caption = Font.system(size: 11)
    public static let callout = Font.system(size: 12)
    public static let body = Font.system(size: 13)
    public static let section = Font.system(size: 13, weight: .semibold)
    public static let proseSize: CGFloat = 14
    /// Replies, the composer, user bubbles: 14 on a 22 line.
    public static let prose = Font.system(size: proseSize)
    public static let proseLineSpacing: CGFloat = 5
    /// Thinking and other asides: 12 at about 1.45.
    public static let asideLineSpacing: CGFloat = 3
    public static let title3 = Font.system(size: 15, weight: .semibold)
    public static let title2 = Font.system(size: 17, weight: .semibold)
    public static let title1 = Font.system(size: 22, weight: .semibold)
    /// The landing greeting: 26 on a 32 line.
    public static let greeting = Font.system(size: 26, weight: .semibold)
    public static let monospaced = Font.system(size: 12.5, design: .monospaced)
    /// Code in a reply (blocks, inline, a tool's output): one size, the callout step, on a 16 line.
    public static let code = Font.system(size: 12, design: .monospaced)
    public static let codeLineSpacing: CGFloat = 2
    /// Code inside a line of prose.
    public static let inlineCode = code
    /// A small label over content (a code block's language, a tool's Output): callout, medium.
    public static let label = Font.system(size: 12, weight: .medium)
    public static let monospacedDigits = Font.system(size: 13).monospacedDigit()
    public static let displayMathSize: CGFloat = 17

    public static let heading = title3
    public static let title = title2
    public static let largeTitle = greeting
}
