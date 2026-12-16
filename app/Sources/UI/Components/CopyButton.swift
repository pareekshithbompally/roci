import AppKit
import SwiftUI

/// Copies text to the clipboard and says so in place for a moment, in place of a toast (docs/design-system.md §7): the
/// icon form turns to a check, the titled form (a popover's or a sheet's button) reads "Copied".
public struct CopyButton: View {
    private let text: String
    private let help: String
    /// The button's words; nil for the icon form.
    private let title: String?
    @State private var copied = false

    /// The icon form, for toolbars and rows.
    public init(_ text: String, help: String = String(localized: "Copy")) {
        self.text = text
        self.help = help
        self.title = nil
    }

    /// The titled form, for a row of buttons.
    public init(_ text: String, title: String) {
        self.text = text
        self.help = title
        self.title = title
    }

    public var body: some View {
        Group {
            if let title {
                ItemAction(
                    copied ? String(localized: "Copied") : title, systemImage: copied ? "checkmark" : "doc.on.doc",
                    action: copy)
            } else {
                IconButton(copied ? "checkmark" : "doc.on.doc", help: help, action: copy)
            }
        }
        .task(id: copied) {
            guard copied else { return }
            try? await Task.sleep(for: Motion.confirmation)
            copied = false
        }
        .disabled(text.isEmpty)
    }

    private func copy() {
        Clipboard.copy(text)
        copied = true
    }
}

#Preview("Copy button") {
    HStack(spacing: Spacing.large) {
        CopyButton("roci://record", help: "Copy link")
        CopyButton("roci://record", title: "Copy")
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
