import SwiftUI

/// The state a live task's mark shows (its row, the activity button).
public enum ActivityMark: Sendable, Hashable {
    case working, recording, paused, waiting, done, failed
}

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

/// One live task, as the old tray drew it: its mark, title, detail line, a bar while it runs, and its buttons, Stop last.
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
        VStack(alignment: .leading, spacing: Spacing.xSmall) {
            HStack(alignment: .top, spacing: Spacing.snug) {
                markView
                    .frame(width: IconSize.small, height: IconSize.small)
                    .padding(.top, Spacing.hairline)
                VStack(alignment: .leading, spacing: Spacing.hairline) {
                    Text(title)
                        .font(Typography.label)
                        .foregroundStyle(Palette.primaryText)
                        .lineLimit(1)
                    detail
                        .font(Typography.caption.monospacedDigit())
                        .foregroundStyle(Palette.secondaryText)
                        .lineLimit(1)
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
            // The bar runs under the words to the row's end, the same length on every row.
            if let fraction {
                ProgressView(value: fraction)
                    .progressViewStyle(.linear)
                    .controlSize(.mini)
                    .tint(Palette.secondaryText)
                    .padding(.leading, IconSize.small + Spacing.snug)
            }
        }
        .padding(.vertical, Spacing.small)
        .padding(.horizontal, Spacing.medium)
        .accessibilityElement(children: .contain)
    }

    @ViewBuilder private var markView: some View {
        switch mark {
        case .working:
            ProgressView().controlSize(.small)
        case .recording:
            Image(systemName: "circle.fill").font(Typography.caption).foregroundStyle(Palette.recording)
        case .paused:
            Image(systemName: "pause.circle.fill").foregroundStyle(Palette.secondaryText)
        case .waiting:
            Image(systemName: "circle.dashed").foregroundStyle(Palette.tertiaryText)
        case .done:
            Image(systemName: "checkmark.circle.fill").foregroundStyle(Palette.success)
        case .failed:
            Image(systemName: "exclamationmark.circle.fill").foregroundStyle(Palette.failure)
        }
    }
}

#Preview("Activity rows", traits: .fixedLayout(width: Layout.activityPopoverWidth, height: Layout.previewShort)) {
    VStack(spacing: .zero) {
        ActivityRow(
            "Weekly design review", mark: .recording,
            actions: [.init("pause.fill", help: "Pause") {}, .init("stop.fill", help: "Stop", tone: .destructive) {}]
        ) { Text("Recording · 12:04") }
        ActivityRow(
            "Whisper Large v3 Turbo", mark: .working, fraction: 0.41, actions: [.init("xmark", help: "Cancel") {}]
        ) {
            Text("Downloading · 612 MB of 1.5 GB · 41%")
        }
        ActivityRow("Q3 roadmap.pdf", mark: .failed) { Text("Couldn't import · The PDF is password-protected") }
    }
    .background(Palette.page)
}
