import SwiftUI

/// The old activity tray as a popover: its count, Clear Finished, and rows that hug up to six, then scroll.
public struct ActivityPopover<Rows: View>: View {
    private let heading: String
    private let clear: (() -> Void)?
    private let rows: Rows

    /// `clear` shows Clear Finished while there is a finished row.
    public init(_ heading: String, clear: (() -> Void)? = nil, @ViewBuilder rows: () -> Rows) {
        self.heading = heading
        self.clear = clear
        self.rows = rows()
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: .zero) {
            HStack(spacing: Spacing.small) {
                Text(heading)
                    .font(Typography.section)
                    .foregroundStyle(Palette.primaryText)
                    .lineLimit(1)
                Spacer(minLength: .zero)
                if let clear {
                    Button(String(localized: "Clear Finished"), action: clear)
                        .buttonStyle(.plain)
                        .font(Typography.callout)
                        .foregroundStyle(Palette.accent)
                }
            }
            .padding(.horizontal, Spacing.medium)
            .frame(height: Control.medium)
            Divider()
            CappedScroll(maxHeight: Layout.activityListMaxHeight) {
                LazyVStack(spacing: .zero) { rows }
            }
        }
        .padding(.vertical, Spacing.xSmall)
        .frame(width: Layout.activityPopoverWidth)
    }
}

#Preview("Activity popover", traits: .fixedLayout(width: Layout.activityPopoverWidth, height: Layout.previewShort)) {
    ActivityPopover("2 tasks", clear: {}) {
        ActivityRow("Hiring sync", mark: .working, fraction: 0.4) { Text("Transcribing · 2/4 · 40%") }
        ActivityRow("Parakeet TDT 0.6B", mark: .done) { Text("Downloaded") }
    }
}
