import SwiftUI

/// Content that rolls to its next state like a dial, within its own line: the old lifts out as the new rises from below.
/// Instant under Reduce Motion.
public struct Rolling<Value: Hashable, Content: View>: View {
    private let value: Value
    private let content: Content

    /// `value` is what the content shows: a new one rolls it on.
    public init(_ value: Value, @ViewBuilder content: () -> Content) {
        self.value = value
        self.content = content()
    }

    public var body: some View {
        ZStack(alignment: .leading) {
            content.id(value).transition(.push(from: .bottom))
        }
        .clipped()
        .motion(Motion.roll, value: value)
    }
}

#Preview("Rolling") {
    @Previewable @State var step = 0
    let words = ["Thinking…", "Searching meetings for “launch”", "Reading Q3 plan.pdf"]
    Rolling(step) { Text(words[step % words.count]) }
        .font(Typography.callout)
        .padding(Spacing.large)
        .background(Palette.page)
        .onTapGesture { step += 1 }
}
