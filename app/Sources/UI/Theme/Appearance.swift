import SwiftUI

/// The app's theme (Settings › General): light, dark, or the system's. Kept on this Mac.
public enum Appearance: String, CaseIterable, Identifiable, Sendable {
    case light, dark, system

    public static let storageKey = "appearance"

    public var id: String { rawValue }

    public var title: String {
        switch self {
        case .light: String(localized: "Light")
        case .dark: String(localized: "Dark")
        case .system: String(localized: "System")
        }
    }

    /// The scheme to force; nil follows the system.
    public var colorScheme: ColorScheme? {
        switch self {
        case .light: .light
        case .dark: .dark
        case .system: nil
        }
    }
}
