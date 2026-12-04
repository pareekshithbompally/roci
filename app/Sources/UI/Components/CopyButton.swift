import AppKit
import SwiftUI

/// Copies text to the clipboard; its icon turns to a check for a moment to say it worked, in place of a toast
/// (docs/design-system.md §7).
public struct CopyButton: View {
    private let text: String
    private let help: String
    @State private var copied = false

    public init(_ text: String, help: String = String(localized: "Copy")) {
        self.text = text
        self.help = help
    }

    public var body: some View {
        IconButton(copied ? "checkmark" : "doc.on.doc", help: help) {
            NSPasteboard.general.clearContents()
            NSPasteboard.general.setString(text, forType: .string)
            copied = true
        }
        .task(id: copied) {
            guard copied else { return }
            try? await Task.sleep(for: Motion.confirmation)
            copied = false
        }
        .disabled(text.isEmpty)
    }
}

#Preview("Copy button") {
    CopyButton("roci://record", help: "Copy link")
        .padding(Spacing.large)
        .background(Palette.page)
}
