import SwiftUI

/// Copies text to the clipboard and says so in place for a moment, in place of a toast.
public struct CopyButton: View {
    /// The mark for copying, here and on a menu's rows.
    public nonisolated static let symbol = "doc.on.doc"
    /// The text, read when clicked; nil copies nothing.
    private let read: () async -> String?
    private let isEmpty: Bool
    private let help: String
    /// The button's words; nil for the icon form.
    private let title: String?
    @State private var copied = false

    /// The icon form, for toolbars and rows.
    public init(_ text: String, help: String = String(localized: "Copy")) {
        self.read = { text }
        self.isEmpty = text.isEmpty
        self.help = help
        self.title = nil
    }

    /// The titled form, for a row of buttons.
    public init(_ text: String, title: String) {
        self.read = { text }
        self.isEmpty = text.isEmpty
        self.help = title
        self.title = title
    }

    /// The icon form for text written on demand (a section Rust renders); nil copies nothing.
    public init(help: String, read: @escaping () async -> String?) {
        self.read = read
        self.isEmpty = false
        self.help = help
        self.title = nil
    }

    public var body: some View {
        Group {
            if let title {
                ItemAction(
                    copied ? String(localized: "Copied") : title, systemImage: copied ? "checkmark" : Self.symbol,
                    action: copy)
            } else {
                IconButton(copied ? "checkmark" : Self.symbol, help: help, action: copy)
            }
        }
        .haptic(Haptic.copied, trigger: copied) { $1 }
        .task(id: copied) {
            guard copied else { return }
            try? await Task.sleep(for: Motion.confirmation)
            copied = false
        }
        .disabled(isEmpty)
    }

    private func copy() {
        Task {
            guard let text = await read() else { return }
            Clipboard.copy(text)
            copied = true
        }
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
