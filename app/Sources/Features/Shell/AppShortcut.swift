import SwiftUI

/// Every keyboard shortcut Roci answers to, written once: the menu commands, the system-wide hot keys and Settings ›
/// Shortcuts all read them from here.
public struct AppShortcut: Identifiable, Sendable {
    public enum Scope: Sendable {
        /// While a Roci window is in front.
        case inApp
        /// From any app (a system-wide hot key).
        case anywhere
    }

    /// What the shortcut does; the app runs it through `ShellViewModel`.
    public enum Command: String, Sendable {
        case search
        case focusComposer
        case newChat
        case openSettings
        case leaveSettings
        case toggleRecording
        case showWindow
    }

    public let command: Command
    public let scope: Scope
    public let key: KeyEquivalent
    public let modifiers: EventModifiers
    public let title: String
    public let symbol: String

    public var id: String { "\(command.rawValue)-\(scope)" }

    /// For a menu item or button.
    public var keyboardShortcut: KeyboardShortcut { KeyboardShortcut(key, modifiers: modifiers) }

    /// The keys as caps, in macOS's order: ⌃ ⌥ ⇧ ⌘, then the key.
    public var keyCaps: [String] {
        let order: [(EventModifiers, String)] = [(.control, "⌃"), (.option, "⌥"), (.shift, "⇧"), (.command, "⌘")]
        return order.filter { modifiers.contains($0.0) }.map(\.1) + [Self.cap(key)]
    }

    private static func cap(_ key: KeyEquivalent) -> String {
        switch key {
        case .escape: String(localized: "esc")
        default: String(key.character).uppercased()
        }
    }

    public static let search = AppShortcut(
        command: .search, scope: .inApp, key: "k", modifiers: .command,
        title: String(localized: "Search meetings and chats"), symbol: "magnifyingglass")

    public static let focusComposer = AppShortcut(
        command: .focusComposer, scope: .inApp, key: "l", modifiers: .command,
        title: String(localized: "Jump to the chat composer"), symbol: "character.cursor.ibeam")

    public static let newChat = AppShortcut(
        command: .newChat, scope: .inApp, key: "n", modifiers: .command,
        title: String(localized: "Start a new chat"), symbol: "square.and.pencil")

    public static let openSettings = AppShortcut(
        command: .openSettings, scope: .inApp, key: ",", modifiers: .command,
        title: String(localized: "Open settings"), symbol: "gearshape")

    public static let leaveSettings = AppShortcut(
        command: .leaveSettings, scope: .inApp, key: .escape, modifiers: [],
        title: String(localized: "Back to the app from settings"), symbol: "arrow.left")

    public static let toggleRecording = AppShortcut(
        command: .toggleRecording, scope: .anywhere, key: "r", modifiers: [.option, .shift],
        title: String(localized: "Start or stop recording"), symbol: "mic")

    public static let showWindow = AppShortcut(
        command: .showWindow, scope: .anywhere, key: "a", modifiers: [.option, .shift],
        title: String(localized: "Show Roci"), symbol: "macwindow")

    public static let newChatAnywhere = AppShortcut(
        command: .newChat, scope: .anywhere, key: "n", modifiers: [.option, .shift],
        title: String(localized: "Start a new chat"), symbol: "square.and.pencil")

    public static let openSettingsAnywhere = AppShortcut(
        command: .openSettings, scope: .anywhere, key: ",", modifiers: [.option, .shift],
        title: String(localized: "Open settings"), symbol: "gearshape")

    /// The shortcuts in Settings › Shortcuts' order.
    public static let all: [AppShortcut] = [
        search, focusComposer, newChat, openSettings, leaveSettings, toggleRecording, showWindow, newChatAnywhere,
        openSettingsAnywhere,
    ]
}
