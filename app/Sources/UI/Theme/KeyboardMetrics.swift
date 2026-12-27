#if os(iOS)
    import UIKit

    /// The iPhone keyboard's sizes: iOS's own keyboard's, as measured beside it in one field.
    struct KeyboardMetrics: Equatable {
        /// The line over the keys, lower than iOS's own, and the gap under it.
        var bar: CGFloat = 36
        let barGap: CGFloat = 6
        var side: CGFloat = 6.5
        /// Between two keys, and between two rows.
        let gap: CGFloat = 6
        var rowGap: CGFloat = 11
        var cap: CGFloat = 42
        /// Under the last row.
        var foot: CGFloat = 0
        let radius: CGFloat = 8
        /// How many letter keys wide the keys beside the third row are, and those beside space.
        let sideKey: CGFloat = 1.35
        let footKey: CGFloat = 2.5
        let bubble = CGSize(width: 1.6, height: 50)
        let bubbleRadius: CGFloat = 12
        let letter = UIFont.systemFont(ofSize: 23)
        let word = UIFont.systemFont(ofSize: 18)
        let symbol = UIImage.SymbolConfiguration(pointSize: 18)
        let bubbleLetter = UIFont.systemFont(ofSize: 36)

        static let rows = 4

        var keysHeight: CGFloat { CGFloat(Self.rows) * cap + CGFloat(Self.rows - 1) * rowGap + foot }

        /// The whole keyboard's.
        var height: CGFloat { bar + barGap + keysHeight }

        /// `hasHomeButton`: iOS draws nothing under the keyboard there, so the keyboard has its own key to the next one.
        static func find(width: CGFloat, isTurned: Bool, hasHomeButton: Bool) -> Self {
            if isTurned { return turned }
            if hasHomeButton { return Self(rowGap: 12, foot: 4) }
            return width >= largeWidth ? large : regular
        }

        /// An Air's, a Plus's or a Pro Max's.
        private static let largeWidth: CGFloat = 414

        private static var regular: Self {
            if #available(iOS 27, *) { Self() } else { Self(cap: 43, foot: 3) }
        }
        private static var large: Self {
            if #available(iOS 27, *) { Self(cap: 45, foot: 7) } else { Self(cap: 45, foot: 5) }
        }
        private static var turned: Self {
            if #available(iOS 27, *) {
                Self(bar: 34, side: 4, rowGap: 8, cap: 32, foot: 2)
            } else {
                Self(bar: 34, side: 4, rowGap: 8, cap: 82 / 3, foot: 4)
            }
        }
    }
#endif
