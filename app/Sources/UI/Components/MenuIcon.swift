import SwiftUI

/// What leads a menu row: an SF Symbol as a line glyph, or an app's own icon.
public enum MenuIcon: Equatable {
    case symbol(String)
    case image(PlatformImage)
}
