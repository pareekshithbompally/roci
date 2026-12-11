import SwiftUI

/// A meeting or file a message is about: its thumbnail or symbol (or what it is going through, in the symbol's place),
/// its name, and a ✕ when it can be removed.
public struct ContextChip: View {
    /// What the chip's item is going through; `label` names it for the pointer and VoiceOver.
    public enum Status: Sendable, Equatable {
        case working(String)
        case failed(String)
    }

    private let title: String
    private let systemImage: String
    private let thumbnail: Image?
    private let status: Status?
    private let onRemove: (() -> Void)?

    public init(
        _ title: String, systemImage: String, thumbnail: Image? = nil, status: Status? = nil,
        onRemove: (() -> Void)? = nil
    ) {
        self.title = title
        self.systemImage = systemImage
        self.thumbnail = thumbnail
        self.status = status
        self.onRemove = onRemove
    }

    public var body: some View {
        HStack(spacing: Spacing.xSmall) {
            // One slot, so the chip never changes width as its status comes and goes.
            ZStack {
                switch status {
                case .working(let label):
                    ProgressView().controlSize(.mini).help(label).accessibilityLabel(label).transition(.opacity)
                case .failed(let label):
                    Image(systemName: "exclamationmark.triangle.fill")
                        .foregroundStyle(Palette.failure)
                        .help(label)
                        .accessibilityLabel(label)
                        .transition(.opacity)
                case nil:
                    symbol.transition(.opacity)
                }
            }
            .frame(width: IconSize.small, height: IconSize.small)
            .motion(Motion.quick, value: status)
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

    @ViewBuilder private var symbol: some View {
        if let thumbnail {
            thumbnail
                .resizable()
                .scaledToFill()
                .clipShape(.rect(cornerRadius: Radius.small))
        } else {
            Image(systemName: systemImage).foregroundStyle(Palette.tertiaryText)
        }
    }
}

#Preview("Context chips") {
    HStack(spacing: Spacing.small) {
        ContextChip("Weekly standup", systemImage: "waveform")
        ContextChip("A meeting with a very long title that truncates", systemImage: "waveform")
        ContextChip("budget.pdf", systemImage: "doc") {}
        ContextChip("report.pdf", systemImage: "doc", status: .working("Indexing"))
        ContextChip("scan.pdf", systemImage: "doc", status: .failed("Couldn’t read"))
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
