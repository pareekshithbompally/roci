import SwiftUI

/// The sidebar's activity button: the running task's mark on Liquid Glass in its colour, then ✓ or !; opens `popover`.
public struct ActivityButton<Popover: View>: View {
    private let mark: ActivityMark
    private let help: String
    private let popover: () -> Popover
    @State private var isOpen = false

    /// `help` is the summary ("Whisper · 40%", "3 tasks"): its tooltip and VoiceOver label.
    public init(mark: ActivityMark, help: String, @ViewBuilder popover: @escaping () -> Popover) {
        self.mark = mark
        self.help = help
        self.popover = popover
    }

    public var body: some View {
        Button {
            isOpen.toggle()
        } label: {
            mark
                .frame(width: Control.small, height: Control.small)
                .glassEffect(
                    .regular.tint(mark.tint.opacity(StatusBadge.Tone.tintStrength)).interactive(), in: .circle
                )
                .contentShape(.circle)
        }
        .buttonStyle(.plain)
        .help(help)
        .accessibilityLabel(help)
        .anchoredPopover(isPresented: $isOpen, arrowEdge: .top, panel: popover)
    }
}

#Preview("Activity button") {
    HStack(spacing: Spacing.small) {
        ActivityButton(mark: ActivityMark("arrow.down.circle", tint: Palette.accent, activity: .pulse), help: "Whisper")
        {
            Text("Downloading")
        }
        ActivityButton(mark: ActivityMark("checkmark.circle.fill", tint: Palette.success), help: "1 task") {
            Text("Downloaded")
        }
    }
    .padding(Spacing.large)
    .background(Palette.sidebar)
}
