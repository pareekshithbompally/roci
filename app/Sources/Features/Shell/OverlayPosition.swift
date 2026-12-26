#if os(macOS)
    import Foundation

    /// Where the dictation overlay shows: under the menu bar, above the Dock, or where it was last dragged (per display).
    public enum OverlayPosition: String, Sendable, CaseIterable {
        case top, bottom, remembered

        public static let storageKey = "dictationOverlayPosition"

        /// The one chosen in Settings, as stored.
        public static var chosen: OverlayPosition {
            UserDefaults.standard.string(forKey: storageKey).flatMap(OverlayPosition.init(rawValue:)) ?? .top
        }

        public var title: String {
            switch self {
            case .top: String(localized: "Top of Screen")
            case .bottom: String(localized: "Bottom of Screen")
            case .remembered: String(localized: "Remember Last Position")
            }
        }
    }
#endif
