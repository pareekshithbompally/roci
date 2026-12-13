import Carbon.HIToolbox
import CoreGraphics
import Features

/// Posts keys into the app in front, paced for it (`PasteRules.keyGap`): ⌘V as four events with the command key
/// pressed explicitly, so remote desktop clients that track modifiers themselves read it as a paste; or the words
/// typed one character at a time for those that read ⌘V as "v".
enum KeyPoster {
    /// ⌘V; false when an event couldn't be made.
    static func paste(gap: Duration) async -> Bool {
        let command = CGKeyCode(kVK_Command)
        let v = CGKeyCode(kVK_ANSI_V)
        let steps: [(CGKeyCode, Bool, CGEventFlags)] = [
            (command, true, .maskCommand), (v, true, .maskCommand), (v, false, .maskCommand), (command, false, []),
        ]
        let source = CGEventSource(stateID: .hidSystemState)
        for (key, down, flags) in steps {
            guard let event = CGEvent(keyboardEventSource: source, virtualKey: key, keyDown: down) else { return false }
            // Explicit flags, so a modifier still held from the shortcut never turns ⌘V into another command.
            event.flags = flags
            event.post(tap: .cghidEventTap)
            if gap > .zero { try? await Task.sleep(for: gap) }
        }
        return true
    }

    /// Types `text`, one character at a time, `gap` apart (none: as fast as the events post).
    static func type(_ text: String, gap: Duration) async {
        let source = CGEventSource(stateID: .hidSystemState)
        for character in text {
            let units = Array(String(character).utf16)
            for down in [true, false] {
                guard let event = CGEvent(keyboardEventSource: source, virtualKey: 0, keyDown: down) else { continue }
                event.flags = []
                event.keyboardSetUnicodeString(stringLength: units.count, unicodeString: units)
                event.post(tap: .cghidEventTap)
            }
            if gap > .zero { try? await Task.sleep(for: gap) }
        }
    }
}
