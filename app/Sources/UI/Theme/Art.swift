import SwiftUI

/// The app's own pictures: brand logo tiles, Settings pane art, the start page's drawings, coding agents' marks.
public enum Art {
    /// A brand's square logo tile (`openai`, `gemma`, `device-mac`, `ai` …).
    public static func logo(_ name: String) -> Image { Image("Logos/\(name)", bundle: .module) }
    /// A Settings pane's art, in the current appearance (`providers`, `welcome-talk` …).
    public static func pane(_ name: String) -> Image { Image("Panes/\(name)", bundle: .module) }
    /// A start page card's drawing, in the current appearance (`OfferArt`).
    static func start(_ name: String) -> Image { Image("Start/\(name)", bundle: .module) }
    /// A one-colour brand mark (`claudecode`, `codex`, `opencode`, `github`).
    public static func mark(_ name: String) -> Image { Image("Marks/\(name)", bundle: .module) }
    public static func picture(_ name: String) -> Image { Image("Pictures/\(name)", bundle: .module) }
    #if os(macOS)
        /// The app's own icon, as the Dock, Finder and update alerts show it (the bundle's `AppIcon`): never a copy.
        @MainActor public static var appIcon: Image { Image(nsImage: NSApp.applicationIconImage) }
    #else
        /// The app's own icon, as the Home Screen shows it (the bundle's primary icon): never a copy.
        @MainActor public static var appIcon: Image {
            let icons = Bundle.main.object(forInfoDictionaryKey: "CFBundleIcons") as? [String: Any]
            let primary = icons?["CFBundlePrimaryIcon"] as? [String: Any]
            let largest = (primary?["CFBundleIconFiles"] as? [String])?.last
            return Image(uiImage: largest.flatMap(UIImage.init(named:)) ?? UIImage())
        }
    #endif
}
