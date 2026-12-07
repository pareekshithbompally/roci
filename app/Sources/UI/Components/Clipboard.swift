import AppKit

/// The system clipboard: the one way the app copies text.
public enum Clipboard {
    public static func copy(_ text: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }
}
