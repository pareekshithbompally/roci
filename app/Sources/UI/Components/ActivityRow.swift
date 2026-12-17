import SwiftUI

/// One of an activity row's buttons.
public struct ActivityRowAction: Identifiable {
    public let systemImage: String
    public let help: String
    public let tone: IconButton.Tone
    public let perform: () -> Void
    public var id: String { systemImage }

    public init(_ systemImage: String, help: String, tone: IconButton.Tone = .neutral, perform: @escaping () -> Void) {
        self.systemImage = systemImage
        self.help = help
        self.tone = tone
        self.perform = perform
    }
}

/// One live task in three columns centred on one line: its mark; its title, detail and bar; its buttons, Stop last.
public struct ActivityRow<Detail: View>: View {
    private let title: String
    private let mark: ActivityMark
    private let fraction: Double?
    private let actions: [ActivityRowAction]
    private let detail: Detail

    /// `detail` is the line under the title; `fraction` draws the bar while the task runs.
    public init(
        _ title: String, mark: ActivityMark, fraction: Double? = nil, actions: [ActivityRowAction] = [],
        @ViewBuilder detail: () -> Detail
    ) {
        self.title = title
        self.mark = mark
        self.fraction = fraction
        self.actions = actions
        self.detail = detail()
    }

    public var body: some View {
        HStack(spacing: Spacing.snug) {
            mark.frame(width: IconSize.rowGlyph)
            VStack(alignment: .leading, spacing: Spacing.hairline) {
                Text(title)
                    .font(Typography.label)
                    .foregroundStyle(Palette.primaryText)
                    .lineLimit(1)
                detail
                    .font(Typography.caption.monospacedDigit())
                    .foregroundStyle(Palette.secondaryText)
                    .lineLimit(1)
                if let fraction {
                    ProgressView(value: fraction)
                        .progressViewStyle(.linear)
                        .controlSize(.mini)
                        .tint(Palette.secondaryText)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if !actions.isEmpty {
                HStack(spacing: .zero) {
                    ForEach(actions) { action in
                        IconButton(action.systemImage, help: action.help, tone: action.tone, action: action.perform)
                    }
                }
            }
        }
        .padding(.vertical, Spacing.small)
        .padding(.leading, Spacing.medium)
        // The last button's icon ends where the popover's title line does, not its clear edge.
        .padding(.trailing, actions.isEmpty ? Spacing.medium : Spacing.medium - Control.iconInset)
        .accessibilityElement(children: .contain)
    }
}

#Preview("Activity rows", traits: .fixedLayout(width: Layout.listPopoverWidth, height: Layout.previewShort)) {
    VStack(spacing: .zero) {
        ActivityRow(
            "Weekly design review", mark: ActivityMark("record.circle.fill", tint: Palette.recording, activity: .pulse),
            actions: [.init("pause.fill", help: "Pause") {}, .init("stop.fill", help: "Stop", tone: .destructive) {}]
        ) { Text("Recording · 12:04") }
        ActivityRow(
            "Whisper Large v3 Turbo", mark: ActivityMark("arrow.down.circle", tint: Palette.accent, activity: .pulse),
            fraction: 0.41, actions: [.init("xmark", help: "Cancel") {}]
        ) {
            Text("Downloading · 612 MB of 1.5 GB · 41%")
        }
        ActivityRow("Q3 roadmap.pdf", mark: ActivityMark("exclamationmark.circle.fill", tint: Palette.failure)) {
            Text("Couldn't import · The PDF is password-protected")
        }
    }
    .background(Palette.page)
}
