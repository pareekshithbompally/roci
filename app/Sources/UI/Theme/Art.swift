import AppKit
import SwiftUI

/// The app's own pictures (`Resources/Art.xcassets`, from the old app's images): brand logo tiles, Settings pane art
/// (light and dark), coding agents' marks.
public enum Art {
    /// A brand's square logo tile (`openai`, `gemma`, `device-mac`, `ai` …).
    public static func logo(_ name: String) -> Image { Image("Logos/\(name)", bundle: .module) }
    /// A Settings pane's or a welcome step's art, in the current appearance (`providers`, `welcome-talk` …).
    public static func pane(_ name: String) -> Image { Image("Panes/\(name)", bundle: .module) }
    /// A one-colour brand mark (`claudecode`, `codex`, `opencode`, `github`).
    public static func mark(_ name: String) -> Image { Image("Marks/\(name)", bundle: .module) }
    public static func picture(_ name: String) -> Image { Image("Pictures/\(name)", bundle: .module) }
    /// The app's own icon, as the Dock, Finder and update alerts show it (the bundle's `AppIcon`): never a copy.
    @MainActor public static var appIcon: Image { Image(nsImage: NSApp.applicationIconImage) }
}
