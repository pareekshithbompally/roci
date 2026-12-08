import AppKit
import Carbon.HIToolbox
import Features
import KeyboardShortcuts
import SwiftUI

/// Registers Roci's system-wide shortcuts (`AppShortcut`'s `.anywhere` ones) with macOS through KeyboardShortcuts, so
/// they work from any app.
@MainActor
enum GlobalHotKeys {
    static func register(_ run: @escaping @MainActor (AppShortcut.Command) -> Void) {
        for shortcut in AppShortcut.all where shortcut.scope == .anywhere {
            guard let key = key(for: shortcut.key) else { continue }
            let name = KeyboardShortcuts.Name(
                shortcut.id, initial: KeyboardShortcuts.Shortcut(key, modifiers: flags(shortcut.modifiers)))
            KeyboardShortcuts.onKeyUp(for: name) { run(shortcut.command) }
        }
    }

    /// Esc, held system-wide only while a dictation into another app listens (`setDictationCancel`), so it cancels that
    /// dictation from any app and is the other apps' own Esc the rest of the time.
    private static let dictationCancel = KeyboardShortcuts.Name(
        "dictationCancel", initial: KeyboardShortcuts.Shortcut(.escape))

    static func registerDictationCancel(_ cancel: @escaping @MainActor () -> Void) {
        KeyboardShortcuts.onKeyDown(for: dictationCancel) { cancel() }
        KeyboardShortcuts.disable(dictationCancel)
    }

    static func setDictationCancel(active: Bool) {
        if active {
            KeyboardShortcuts.enable(dictationCancel)
        } else {
            KeyboardShortcuts.disable(dictationCancel)
        }
    }

    private static func key(for key: KeyEquivalent) -> KeyboardShortcuts.Key? {
        keyCodes[key.character].map { KeyboardShortcuts.Key(rawValue: $0) }
    }

    private static func flags(_ modifiers: SwiftUI.EventModifiers) -> NSEvent.ModifierFlags {
        var flags: NSEvent.ModifierFlags = []
        if modifiers.contains(.control) { flags.insert(.control) }
        if modifiers.contains(.option) { flags.insert(.option) }
        if modifiers.contains(.shift) { flags.insert(.shift) }
        if modifiers.contains(.command) { flags.insert(.command) }
        return flags
    }

    /// The keys a shortcut may use, by the character it types (Carbon's ANSI key codes).
    private static let keyCodes: [Character: Int] = [
        "a": kVK_ANSI_A, "b": kVK_ANSI_B, "c": kVK_ANSI_C, "d": kVK_ANSI_D, "e": kVK_ANSI_E, "f": kVK_ANSI_F,
        "g": kVK_ANSI_G, "h": kVK_ANSI_H, "i": kVK_ANSI_I, "j": kVK_ANSI_J, "k": kVK_ANSI_K, "l": kVK_ANSI_L,
        "m": kVK_ANSI_M, "n": kVK_ANSI_N, "o": kVK_ANSI_O, "p": kVK_ANSI_P, "q": kVK_ANSI_Q, "r": kVK_ANSI_R,
        "s": kVK_ANSI_S, "t": kVK_ANSI_T, "u": kVK_ANSI_U, "v": kVK_ANSI_V, "w": kVK_ANSI_W, "x": kVK_ANSI_X,
        "y": kVK_ANSI_Y, "z": kVK_ANSI_Z, ",": kVK_ANSI_Comma, ".": kVK_ANSI_Period,
    ]
}
