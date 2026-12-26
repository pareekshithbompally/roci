import SwiftUI

/// Words as they are heard, in a bubble: they fill the width it gives from its start, and each stays where it came.
public struct HeardWords: View {
    private let words: String
    private let given: String
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var width: CGFloat = .zero

    /// `given`: the start of `words`, on show before, so it isn't said again.
    public init(_ words: String, given: String = "") {
        self.words = words
        self.given = given
    }

    public var body: some View {
        LiveWords(committed: words, tentative: "", look: .composer(width: width), given: given)
            // Measured once for its text size: another one sets the words afresh.
            .id(typeSize)
            .frame(minWidth: .zero, maxWidth: .infinity, alignment: .leading)
            .onGeometryChange(for: CGFloat.self, of: \.size.width) { width = $0 }
    }
}

#Preview("Heard words") {
    HeardWords("What did we decide about the launch, and who is telling the customers about it?")
        .padding(Spacing.large)
        .background(Palette.bubble, in: .rect(cornerRadius: Radius.bubble))
        .frame(width: Layout.dictationHUDTextWidth)
        .padding(Spacing.large)
        .background(Palette.page)
        .motionStill(true)
}
