import SwiftUI

/// The kit's popover of rows (the activity tray, a reply's sources): its title, one action, and rows that hug up to six,
/// then scroll.
public struct ListPopover<Rows: View>: View {
    private let title: String
    private let action: (title: String, run: () -> Void)?
    private let rows: Rows

    /// `action` is the one thing done to the whole list (Clear Finished), in the title's line.
    public init(_ title: String, action: (title: String, run: () -> Void)? = nil, @ViewBuilder rows: () -> Rows) {
        self.title = title
        self.action = action
        self.rows = rows()
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: .zero) {
            HStack(spacing: Spacing.small) {
                Text(title)
                    .font(Typography.section)
                    .foregroundStyle(Palette.primaryText)
                    .lineLimit(1)
                Spacer(minLength: .zero)
                if let action {
                    Button(action.title, action: action.run)
                        .buttonStyle(.plain)
                        .font(Typography.callout)
                        .foregroundStyle(Palette.accent)
                }
            }
            .padding(.horizontal, Spacing.medium)
            .frame(height: Control.medium)
            Divider()
            CappedScroll(maxHeight: Layout.listPopoverMaxHeight) {
                LazyVStack(spacing: .zero) { rows }
            }
        }
        .padding(.vertical, Spacing.xSmall)
        .frame(width: Layout.listPopoverWidth)
    }
}

/// A row of a `ListPopover` that opens something: its symbol, title, where it is from, and a line of its words.
public struct ListPopoverRow: View {
    private let title: String
    private let detail: String?
    private let excerpt: String?
    private let systemImage: String
    private let open: () -> Void
    @State private var isHovered = false

    public init(
        _ title: String, detail: String? = nil, excerpt: String? = nil, systemImage: String, open: @escaping () -> Void
    ) {
        self.title = title
        self.detail = detail
        self.excerpt = excerpt
        self.systemImage = systemImage
        self.open = open
    }

    public var body: some View {
        Button(action: open) {
            HStack(alignment: .firstTextBaseline, spacing: Spacing.small) {
                Glyph.symbol(systemImage).view(style: .line, tint: Palette.secondaryText)
                VStack(alignment: .leading, spacing: Spacing.hairline) {
                    Text(title).font(Typography.label).foregroundStyle(Palette.primaryText).lineLimit(2)
                    if let detail {
                        Text(detail).font(Typography.caption).foregroundStyle(Palette.secondaryText).lineLimit(1)
                    }
                    if let excerpt {
                        Text(excerpt).font(Typography.caption).foregroundStyle(Palette.tertiaryText).lineLimit(2)
                    }
                }
                .multilineTextAlignment(.leading)
                Spacer(minLength: .zero)
            }
            .padding(.horizontal, Spacing.small)
            .padding(.vertical, Spacing.small)
            .background(isHovered ? Palette.fill : .clear, in: .rect(cornerRadius: Radius.small))
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .onHover { isHovered = $0 }
        .padding(.horizontal, Spacing.xSmall)
    }
}

extension View {
    /// A `ListPopover` from the control that opens it.
    public func listPopover<Rows: View>(
        isPresented: Binding<Bool>, @ViewBuilder list: @escaping () -> ListPopover<Rows>
    ) -> some View {
        anchoredPopover(isPresented: isPresented, arrowEdge: .top, panel: list)
    }
}

#Preview("List popover: activity", traits: .fixedLayout(width: Layout.listPopoverWidth, height: Layout.previewShort)) {
    ListPopover("2 tasks", action: ("Clear Finished", {})) {
        ActivityRow(
            "Hiring sync", mark: ActivityMark("arrow.down.circle", tint: Palette.accent, activity: .pulse),
            fraction: 0.4
        ) { Text("Transcribing · 2/4 · 40%") }
        ActivityRow("Parakeet TDT 0.6B", mark: ActivityMark("checkmark.circle.fill", tint: Palette.success)) {
            Text("Downloaded")
        }
    }
}

#Preview("List popover: sources", traits: .fixedLayout(width: Layout.listPopoverWidth, height: Layout.previewShort)) {
    ListPopover("2 web sources") {
        ListPopoverRow("Creating images with ChatGPT", detail: "openai.com", systemImage: "globe") {}
        ListPopoverRow("How to use an image generator", detail: "shopify.com", systemImage: "globe") {}
    }
}
