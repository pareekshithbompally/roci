import SwiftUI

/// A meeting or file a message is about: its thumbnail or symbol, its name, what it is going through (its progress in the
/// symbol's place, its words beside the name), and a ✕ when it can be removed.
public struct ContextChip: View {
    /// What the chip's item is going through, in words beside its name.
    public enum Status: Sendable, Equatable {
        /// Being worked on: how far (`fraction`; nil before it starts).
        case working(String, fraction: Double?)
        case failed(String)

        var label: String {
            switch self {
            case .working(let label, _), .failed(let label): label
            }
        }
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
            ZStack {
                switch status {
                case .working(_, let fraction): ProgressRing(fraction ?? 0).transition(.opacity)
                case .failed:
                    Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(Palette.failure)
                        .transition(.opacity)
                case nil: symbol.transition(.opacity)
                }
            }
            .frame(width: IconSize.small, height: IconSize.small)
            .accessibilityHidden(true)
            Text(title).lineLimit(1).truncationMode(.middle)
            // Its numbers count over as they change; the words go once it is done.
            if let status {
                Text(status.label)
                    .foregroundStyle(Palette.tertiaryText)
                    .contentTransition(.numericText())
                    .fixedSize()
                    .layoutPriority(1)
                    .transition(.opacity)
            }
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
        .motion(Motion.quick, value: status)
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
        ContextChip("report.pdf", systemImage: "doc", status: .working("Indexing 42%", fraction: 0.42))
        ContextChip("scan.pdf", systemImage: "doc", status: .failed("Couldn’t read"))
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
