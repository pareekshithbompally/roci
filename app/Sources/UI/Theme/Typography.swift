import SwiftUI

/// Text styles: Dynamic Type styles only, so the text follows the system's size.
public enum Typography {
    public static let largeTitle = Font.largeTitle.weight(.semibold)
    public static let title = Font.title2.weight(.semibold)
    public static let heading = Font.headline
    public static let body = Font.body
    public static let callout = Font.callout
    public static let caption = Font.caption
    public static let monospaced = Font.body.monospaced()
    public static let monospacedDigits = Font.body.monospacedDigit()
}
