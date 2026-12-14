import SwiftUI

/// The sidebar's activity button: a spinner while work runs, then ✓ (or ! when a task failed); it opens `popover`.
public struct ActivityButton<Popover: View>: View {
    private let mark: ActivityMark
    private let help: String
    private let popover: () -> Popover
    @State private var isOpen = false
    @State private var isHovered = false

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
            markView
                .frame(width: IconSize.glyphBox, height: IconSize.glyphBox)
                .frame(width: Control.small, height: Control.small)
                .background(isHovered || isOpen ? Palette.fill : .clear, in: .rect(cornerRadius: Radius.small))
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .onHover { isHovered = $0 }
        .help(help)
        .accessibilityLabel(help)
        .anchoredPopover(isPresented: $isOpen, arrowEdge: .top, panel: popover)
    }

    @ViewBuilder private var markView: some View {
        switch mark {
        case .failed:
            Image(systemName: "exclamationmark.circle").fontWeight(SymbolWeight.line).foregroundStyle(Palette.failure)
        case .done, .waiting:
            Image(systemName: "checkmark.circle").fontWeight(SymbolWeight.line).foregroundStyle(Palette.secondaryText)
        case .working, .recording, .paused:
            ProgressView().controlSize(.small)
        }
    }
}
