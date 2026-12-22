import SwiftUI

/// A page's find bar under its toolbar, as Safari's and Notes': the field, where it is among the matches, ‹ › and ✕.
public struct FindBar: View {
    @Binding private var query: String
    private let prompt: String
    /// Where it is among the matches ("3 of 12"); nil while there is nothing to step through.
    private let position: String?
    private let onStep: ((Int) -> Void)?
    private let onClose: () -> Void
    @Environment(\.widthClass) private var widthClass

    /// `onStep`: +1 the next match (›, Return), −1 the one before (‹), nil for a list, which filters; `onClose`: ✕ or Esc.
    public init(
        _ prompt: String, query: Binding<String>, position: String?, onStep: ((Int) -> Void)?,
        onClose: @escaping () -> Void
    ) {
        self.prompt = prompt
        _query = query
        self.position = position
        self.onStep = onStep
        self.onClose = onClose
    }

    public var body: some View {
        HStack(spacing: Spacing.small) {
            SearchField(prompt, text: $query, focusesOnAppear: true, onSubmit: { onStep?(1) }, onCancel: onClose)
                .frame(maxWidth: Layout.findFieldWidth)
            if let position {
                Text(position).font(Typography.caption).monospacedDigit().foregroundStyle(Palette.secondaryText)
            }
            if let onStep {
                IconButton("chevron.left", help: String(localized: "Previous Match")) { onStep(-1) }
                    .disabled(position == nil)
                IconButton("chevron.right", help: String(localized: "Next Match")) { onStep(1) }
                    .disabled(position == nil)
            }
            IconButton("xmark", help: String(localized: "Done")) { onClose() }
            Spacer(minLength: .zero)
        }
        .padding(.horizontal, widthClass.gutter)
        .padding(.vertical, Spacing.small)
        .background(Palette.page)
        .overlay(alignment: .bottom) { Divider() }
    }
}

#Preview("Find bar", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    @Previewable @State var query = "pricing"
    VStack(spacing: .zero) {
        FindBar("Find in Meeting", query: $query, position: "3 of 12", onStep: { _ in }, onClose: {})
        Spacer()
    }
    .background(Palette.page)
}
