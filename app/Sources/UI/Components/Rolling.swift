import SwiftUI

/// Content that turns to its next state like a picker wheel, within its own line: the old tips back as it rises away and
/// the new turns up into place from below. Instant under Reduce Motion.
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
            content.id(value).transition(DrumTurn().combined(with: .push(from: .bottom)))
        }
        .clipped()
        .motion(Motion.roll, value: value)
    }
}

/// A line on a turning drum: tipped as it comes up from below, upright in place, tipped the other way as it rises away.
private struct DrumTurn: Transition {
    func body(content: Content, phase: TransitionPhase) -> some View {
        content.rotation3DEffect(
            .degrees(phase.value * Motion.rollTilt), axis: Motion.rollAxis, perspective: Motion.rollPerspective)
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
