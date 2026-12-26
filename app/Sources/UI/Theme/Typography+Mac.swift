#if os(macOS)
    import AppKit
    import SwiftUI

    extension Typography {
        /// The scale's sizes, points: macOS's text-style sizes, and prose, the reading size between Body and Title 3.
        public enum Size {
            /// macOS Subheadline.
            public static let caption: CGFloat = 11
            public static let callout: CGFloat = 12
            public static let body: CGFloat = 13
            /// Replies, the composer, user bubbles.
            public static let prose: CGFloat = 14
            public static let title3: CGFloat = 15
            public static let title2: CGFloat = 17
            public static let title1: CGFloat = 22
            public static let largeTitle: CGFloat = 26
        }

        /// Prose for the system text view (Markdown pages): the same size.
        public static var appKitProse: PlatformFont { .systemFont(ofSize: Size.prose) }
        /// An inline formula's size: the prose's.
        static var inlineMathSize: CGFloat { Size.prose }
        /// One prose line's own height, without the space under it.
        static let proseLineHeight: CGFloat = 17

        /// Letter spacing on every non-code style: offsets macOS's SF Pro tightening (−0.15 pt at 14).
        public static let tracking: CGFloat = 0.2
    }

    extension TextStyle {
        var systemFont: Font { .system(size: size, weight: weight, design: design) }

        /// The style's font for the system text view (`ProseText`).
        @MainActor func appKitFont(isItalic: Bool = false) -> PlatformFont {
            let sized = PlatformFont.systemFont(ofSize: size, weight: appKitWeight)
            let designed =
                design == .monospaced ? PlatformFont.monospacedSystemFont(ofSize: size, weight: appKitWeight) : sized
            guard isItalic else { return designed }
            return NSFontManager.shared.convert(designed, toHaveTrait: .italicFontMask)
        }
    }
#endif
