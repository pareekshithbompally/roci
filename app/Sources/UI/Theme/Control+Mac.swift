#if os(macOS)
    import SwiftUI

    extension Control {
        /// Heights of icon buttons, chips and rows.
        public static let xSmall: CGFloat = 24
        public static let small: CGFloat = 28
        public static let medium: CGFloat = 32
        public static let large: CGFloat = 36
    }

    extension IconSize {
        public static let xSmall: CGFloat = 14
        public static let small: CGFloat = 16
        /// The box an icon button's symbol never outgrows, and the type size whose circled symbols just fill it (measured).
        public static let glyphBox: CGFloat = 15
        public static let glyphType: CGFloat = 13
        public static let medium: CGFloat = 20
        public static let large: CGFloat = 24
        /// A menu's logos.
        public static let menu = small
        public static let xLarge: CGFloat = 40
        /// The mark on the welcome page.
        public static let hero: CGFloat = 96
    }

    extension Layout {
        /// How far down the welcome page its colours reach, faded out before the words.
        public static let welcomeSweep: CGFloat = 280
    }
#endif
