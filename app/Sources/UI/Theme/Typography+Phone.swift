#if os(iOS)
    import SwiftUI
    import UIKit

    extension Typography {
        /// The scale's sizes, points: iOS's text styles at the standard text size, which each size then scales with.
        public enum Size {
            /// iOS Footnote.
            public static let caption: CGFloat = 13
            /// iOS Subheadline.
            public static let callout: CGFloat = 15
            public static let body: CGFloat = 17
            /// Replies, the composer, user bubbles.
            public static let prose: CGFloat = 17
            public static let title3: CGFloat = 20
            public static let title2: CGFloat = 22
            public static let title1: CGFloat = 28
            public static let largeTitle: CGFloat = 34
        }

        /// Prose for the system text view (the composer, a sent message): iOS Body, at the reader's text size.
        public static var appKitProse: PlatformFont { .preferredFont(forTextStyle: .body) }
        /// An inline formula's size: the prose's.
        static var inlineMathSize: CGFloat { appKitProse.pointSize }
        /// One body line's height at the standard text size.
        static let bodyLine: CGFloat = 20.5
        /// One prose line's own height at the reader's text size, without the space under it.
        static var proseLineHeight: CGFloat { (appKitProse.pointSize * proseLine).rounded() }
        /// A prose line's height as a share of its size.
        private static let proseLine: CGFloat = 1.18
        /// Letter spacing: iOS sets its own.
        public static let tracking: CGFloat = 0
    }

    extension TextStyle {
        /// Set by text style, not size, so it follows Dynamic Type.
        var systemFont: Font { .system(textStyle.swiftUI, design: design, weight: weight) }

        /// The style's font for the system text view.
        @MainActor func appKitFont(isItalic: Bool = false) -> PlatformFont {
            let scaled = UIFontMetrics(forTextStyle: textStyle.uiKit).scaledValue(for: size)
            if design == .monospaced { return .monospacedSystemFont(ofSize: scaled, weight: appKitWeight) }
            let sized = UIFont.systemFont(ofSize: scaled, weight: appKitWeight)
            guard isItalic, let slanted = sized.fontDescriptor.withSymbolicTraits(.traitItalic) else { return sized }
            return UIFont(descriptor: slanted, size: scaled)
        }

        /// The iOS text style this size is.
        private var textStyle: (swiftUI: Font.TextStyle, uiKit: UIFont.TextStyle) {
            switch size {
            case Typography.Size.caption: (.footnote, .footnote)
            case Typography.Size.callout: (.subheadline, .subheadline)
            case Typography.Size.title3: (.title3, .title3)
            case Typography.Size.title2: (.title2, .title2)
            case Typography.Size.title1: (.title, .title1)
            case Typography.Size.largeTitle: (.largeTitle, .largeTitle)
            default: (.body, .body)
            }
        }
    }
#endif
