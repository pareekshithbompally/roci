import SwiftUI

#if os(macOS)
    import AppKit

    public typealias PlatformColor = NSColor
    public typealias PlatformFont = NSFont
    public typealias PlatformImage = NSImage
    typealias PlatformView = NSView
#else
    import UIKit

    public typealias PlatformColor = UIColor
    public typealias PlatformFont = UIFont
    public typealias PlatformImage = UIImage
    typealias PlatformView = UIView
#endif

/// The one place the kit names each system's own drawing types; everything else uses these.
extension Color {
    init(platform color: PlatformColor) {
        #if os(macOS)
            self.init(nsColor: color)
        #else
            self.init(uiColor: color)
        #endif
    }
}

extension Image {
    public init(platform image: PlatformImage) {
        #if os(macOS)
            self.init(nsImage: image)
        #else
            self.init(uiImage: image)
        #endif
    }
}

extension PlatformColor {
    /// A colour that follows the appearance it is drawn in.
    static func adaptive(light: PlatformColor, dark: PlatformColor) -> PlatformColor {
        #if os(macOS)
            NSColor(name: nil) { $0.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua ? dark : light }
        #else
            UIColor { $0.userInterfaceStyle == .dark ? dark : light }
        #endif
    }

    static func srgb(red: CGFloat, green: CGFloat, blue: CGFloat) -> PlatformColor {
        #if os(macOS)
            NSColor(srgbRed: red, green: green, blue: blue, alpha: 1)
        #else
            UIColor(red: red, green: green, blue: blue, alpha: 1)
        #endif
    }
}

/// The screen's pixels to a point, for pictures drawn ahead of time.
@MainActor var screenScale: CGFloat {
    #if os(macOS)
        NSScreen.main?.backingScaleFactor ?? 2
    #else
        UITraitCollection.current.displayScale
    #endif
}
