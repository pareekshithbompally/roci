import Client
import SwiftUI
import UI

/// What the chat's cards about Apple's apps need from the shell: each app's own icon, a note opened, and the System
/// Settings pane that allows it. Without a shell above (a preview) icons are symbols and nothing opens.
public struct AppleApps: Sendable {
    /// The app's own name, which its notes' folder has too.
    var appName = ""
    var icon: @MainActor @Sendable (AppleApp) -> Image? = { _ in nil }
    var openNote: @MainActor @Sendable (_ id: String) -> Void = { _ in }
    var openSettings: @MainActor @Sendable (AppleApp) -> Void = { _ in }

    @MainActor func glyph(_ app: AppleApp) -> Glyph {
        icon(app).map(Glyph.art) ?? .symbol(app.symbol)
    }
}

extension EnvironmentValues {
    @Entry var appleApps = AppleApps()
}

extension AppleApp {
    var symbol: String {
        switch self {
        case .notes: "note.text"
        case .calendar: "calendar"
        }
    }

    var name: String {
        switch self {
        case .notes: String(localized: "Notes")
        case .calendar: String(localized: "Calendar")
        }
    }

    /// The integration with the same app: its bundle and its macOS permission are the same.
    var integration: IntegrationKind {
        switch self {
        case .notes: .appleNotes
        case .calendar: .calendar
        }
    }
}
