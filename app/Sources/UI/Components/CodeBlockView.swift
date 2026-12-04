import AppKit
import SwiftUI

/// A code block: monospaced, scrolls sideways, with its language and a copy button.
struct CodeBlockView: View {
    let language: String?
    let code: String
    @State private var copied = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text(language ?? "")
                    .font(Typography.caption)
                    .foregroundStyle(Palette.secondaryText)
                Spacer()
                Button {
                    NSPasteboard.general.clearContents()
                    NSPasteboard.general.setString(code, forType: .string)
                    copied = true
                } label: {
                    Label(copied ? "Copied" : "Copy", systemImage: copied ? "checkmark" : "doc.on.doc")
                        .labelStyle(.iconOnly)
                }
                .buttonStyle(.borderless)
                .help("Copy")
            }
            .padding(.horizontal, Spacing.medium)
            .padding(.top, Spacing.small)
            ScrollView(.horizontal) {
                Text(code)
                    .font(Typography.monospaced)
                    .padding(Spacing.medium)
            }
        }
        .background(Palette.fill, in: .rect(cornerRadius: Radius.medium))
    }
}

#Preview("Code block") {
    CodeBlockView(language: "swift", code: "let answer = 42\nprint(answer)")
        .frame(width: Layout.chatColumn)
        .padding(Spacing.large)
        .background(Palette.page)
}
