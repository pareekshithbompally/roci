import SwiftUI
import UI

/// Dictated words on their way from over the composer to the message they become, drawn over the whole chat.
struct RisingQuestion: View {
    let turn: ChatTurn
    /// The voice row's top edge as the words were sent.
    @State private var start: CGFloat
    private let onRisen: () -> Void
    @State private var hasRisen = false

    init(turn: ChatTurn, from rowTop: CGFloat, onRisen: @escaping () -> Void) {
        self.turn = turn
        _start = State(initialValue: rowTop)
        self.onRisen = onRisen
    }

    var body: some View {
        // The bubble's own margins are wider than the words' were: its text starts exactly on theirs.
        RisingBubbleLayout(
            hasRisen: hasRisen, bottom: start, leading: Spacing.medium - Spacing.large, top: Layout.sentQuestionTop
        ) {
            QuestionBubble(turn: turn, hasGround: hasRisen)
        }
        .pageColumn()
        .allowsHitTesting(false)
        .accessibilityHidden(true)
        .onAppear {
            withAnimation(Motion.messageSend) {
                hasRisen = true
            } completion: {
                onRisen()
            }
        }
    }
}
