#if os(macOS)
    import SwiftUI

    /// Every keyboard shortcut the app answers to, written once.
    public struct AppShortcut: Identifiable, Sendable {
        public enum Scope: Sendable {
            /// While the app's window is in front.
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
            /// Dictate into the app in front; again to stop and paste.
            case dictateAnywhere
            case showWindow

            /// It runs in the background: the app's window stays where it is.
            public var staysInBackground: Bool { self == .toggleRecording || self == .dictateAnywhere }
        }

        public let command: Command
        public let scope: Scope
        public let key: KeyEquivalent
        public let modifiers: EventModifiers
        public let symbol: String

        public var id: String { "\(command.rawValue)-\(scope)" }

        /// What it does, as Settings › Shortcuts lists it.
        public func title(appName: String) -> String {
            switch command {
            case .search: String(localized: "Search meetings and chats")
            case .focusComposer: String(localized: "Jump to the chat composer")
            case .newChat: String(localized: "Start a new chat")
            case .openSettings: String(localized: "Open settings")
            case .leaveSettings: String(localized: "Back to the app from settings")
            case .toggleRecording: String(localized: "Start or stop recording")
            case .dictateAnywhere: String(localized: "Dictate into any app")
            case .showWindow: String(localized: "Show \(appName)")
            }
        }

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
            command: .search, scope: .inApp, key: "k", modifiers: .command, symbol: "magnifyingglass")

        public static let focusComposer = AppShortcut(
            command: .focusComposer, scope: .inApp, key: "l", modifiers: .command, symbol: "character.cursor.ibeam")

        public static let newChat = AppShortcut(
            command: .newChat, scope: .inApp, key: "n", modifiers: .command, symbol: "square.and.pencil")

        public static let openSettings = AppShortcut(
            command: .openSettings, scope: .inApp, key: ",", modifiers: .command, symbol: "gearshape")

        public static let leaveSettings = AppShortcut(
            command: .leaveSettings, scope: .inApp, key: .escape, modifiers: [], symbol: "arrow.left")

        public static let toggleRecording = AppShortcut(
            command: .toggleRecording, scope: .anywhere, key: "r", modifiers: [.option, .shift], symbol: "mic")

        public static let dictateAnywhere = AppShortcut(
            command: .dictateAnywhere, scope: .anywhere, key: "d", modifiers: [.option, .shift], symbol: "waveform")

        public static let showWindow = AppShortcut(
            command: .showWindow, scope: .anywhere, key: "a", modifiers: [.option, .shift], symbol: "macwindow")

        public static let newChatAnywhere = AppShortcut(
            command: .newChat, scope: .anywhere, key: "n", modifiers: [.option, .shift], symbol: "square.and.pencil")

        public static let openSettingsAnywhere = AppShortcut(
            command: .openSettings, scope: .anywhere, key: ",", modifiers: [.option, .shift], symbol: "gearshape")

        /// The shortcuts in Settings › Shortcuts' order.
        public static let all: [AppShortcut] = [
            search, focusComposer, newChat, openSettings, leaveSettings, toggleRecording, dictateAnywhere, showWindow,
            newChatAnywhere, openSettingsAnywhere,
        ]
    }
#endif
