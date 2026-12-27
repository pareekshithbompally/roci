#if os(iOS)
    import SwiftUI

    extension Control {
        /// Heights of icon buttons, chips and rows.
        public static let xSmall: CGFloat = 28
        public static let small: CGFloat = 36
        public static let medium: CGFloat = 44
        public static let large: CGFloat = 50
        /// A row's button (`.pill`).
        public static let pill: CGFloat = 34
        /// What stands in a bar at the thumb: Home's field, the microphone, a dictation's Cancel and Done.
        public static let bar: CGFloat = 48
        /// The least a finger is given to tap (Apple's guideline), whatever size the control is drawn.
        public static let touch: CGFloat = 44
    }

    extension IconSize {
        public static let xSmall: CGFloat = 16
        public static let small: CGFloat = 20
        /// The box an icon button's symbol never outgrows, and the type size whose circled symbols just fill it.
        public static let glyphBox: CGFloat = 20
        public static let glyphType: CGFloat = 17
        public static let medium: CGFloat = 24
        public static let large: CGFloat = 28
        /// A menu's logos: as in every list.
        public static let menu = large
        public static let xLarge: CGFloat = 44
        /// The mark on the welcome page.
        public static let hero: CGFloat = 120
    }

    extension View {
        /// A page's or a sheet's own large buttons, on glass: `action` for a whole screen.
        @ViewBuilder public func pageAction(_ role: ActionRole) -> some View {
            switch role {
            case .primary: buttonStyle(.glassProminent).mainActionColors().controlSize(.extraLarge)
            case .secondary: buttonStyle(.glass).foregroundStyle(Palette.primaryText).controlSize(.extraLarge)
            }
        }
    }

    extension Layout {
        /// How far down the welcome page its colours reach, faded out before the words.
        public static let welcomeSweep: CGFloat = 420
    }
#endif
