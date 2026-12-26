import SwiftUI

/// What leads a menu row: an SF Symbol as a line glyph, or an app's own icon.
public enum MenuIcon {
    case symbol(String)
    case image(PlatformImage)
}
