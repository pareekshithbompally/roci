import SwiftUI

/// A meeting or file a message is about, as a small chip: its symbol and name, and a ✕ when it can be removed (the
/// composer). Above a sent message it reads only.
public struct ContextChip: View {
    private let title: String
    private let systemImage: String
    private let onRemove: (() -> Void)?

    public init(_ title: String, systemImage: String, onRemove: (() -> Void)? = nil) {
        self.title = title
        self.systemImage = systemImage
        self.onRemove = onRemove
    }

    public var body: some View {
        HStack(spacing: Spacing.xSmall) {
            Image(systemName: systemImage).foregroundStyle(Palette.tertiaryText)
            Text(title).lineLimit(1).truncationMode(.middle)
            if let onRemove {
                Button(String(localized: "Remove \(title)"), systemImage: "xmark", action: onRemove)
                    .labelStyle(.iconOnly)
                    .buttonStyle(.plain)
                    .foregroundStyle(Palette.tertiaryText)
            }
        }
        .font(Typography.callout)
        .foregroundStyle(Palette.secondaryText)
        .frame(maxWidth: Layout.chipMaxWidth, alignment: .leading)
        .fixedSize(horizontal: true, vertical: false)
        .padding(.horizontal, Spacing.small)
        .padding(.vertical, Spacing.hairline)
        .background(Palette.layer2, in: .rect(cornerRadius: Radius.small))
    }
}

#Preview("Context chips") {
    HStack(spacing: Spacing.small) {
        ContextChip("Weekly standup", systemImage: "waveform")
        ContextChip("A meeting with a very long title that truncates", systemImage: "waveform")
        ContextChip("budget.pdf", systemImage: "doc") {}
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
