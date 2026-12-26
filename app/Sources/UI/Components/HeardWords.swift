import SwiftUI

/// Words as they are heard, for a bubble at the trailing edge: they widen it to `room`, then add lines under one another.
public struct HeardWords: View {
    private let words: String
    private let given: String
    private let room: CGFloat
    @Environment(\.dynamicTypeSize) private var typeSize

    /// `given`: the start of `words`, on show before, so it isn't said again; `room`: the widest a line may be.
    public init(_ words: String, given: String = "", room: CGFloat) {
        self.words = words
        self.given = given
        self.room = room
    }

    public var body: some View {
        LiveWords(committed: words, tentative: "", look: .bubble(room: room), given: given)
            // Measured once for its text size: another one sets the words afresh.
            .id(typeSize)
    }
}

#Preview("Heard words") {
    VStack(alignment: .trailing, spacing: Spacing.large) {
        ForEach([1, 4], id: \.self) {
            HeardWords(String(repeating: "What did we decide? ", count: $0), room: Layout.dictationHUDTextWidth)
                .padding(Spacing.large)
                .background(Palette.bubble, in: .rect(cornerRadius: Radius.bubble))
        }
    }
    .padding(Spacing.large)
    .background(Palette.page)
    .motionStill(true)
}
