import SwiftUI

/// A meeting or file a message is about: its thumbnail or symbol, its name, and a ✕ when it can be removed.
public struct ContextChip: View {
    private let title: String
    private let systemImage: String
    private let thumbnail: Image?
    private let onRemove: (() -> Void)?

    public init(_ title: String, systemImage: String, thumbnail: Image? = nil, onRemove: (() -> Void)? = nil) {
        self.title = title
        self.systemImage = systemImage
        self.thumbnail = thumbnail
        self.onRemove = onRemove
    }

    public var body: some View {
        HStack(spacing: Spacing.xSmall) {
            if let thumbnail {
                thumbnail
                    .resizable()
                    .scaledToFill()
                    .frame(width: IconSize.small, height: IconSize.small)
                    .clipShape(.rect(cornerRadius: Radius.small))
            } else {
                Image(systemName: systemImage).foregroundStyle(Palette.tertiaryText)
            }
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
