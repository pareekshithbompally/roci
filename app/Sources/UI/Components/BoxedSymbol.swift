import SwiftUI

/// An SF Symbol in the glyph box: at its own type size, so ✕ and ‹ keep their drawn size beside a circled symbol, and
/// scaled down only when it would outgrow the box (a trash can, a speaker).
public struct BoxedSymbol: View {
    private let systemImage: String

    public init(_ systemImage: String) {
        self.systemImage = systemImage
    }

    public var body: some View {
        ViewThatFits {
            Image(systemName: systemImage)
                .font(.system(size: IconSize.glyphType, weight: SymbolWeight.line))
            Image(systemName: systemImage)
                .resizable()
                .fontWeight(SymbolWeight.line)
                .scaledToFit()
        }
        .frame(width: IconSize.glyphBox, height: IconSize.glyphBox)
    }
}

#Preview("Boxed symbols") {
    HStack(spacing: Spacing.small) {
        ForEach(["xmark", "stop.fill", "chevron.right", "info.circle", "trash", "speaker.wave.2"], id: \.self) {
            BoxedSymbol($0).border(Palette.hairline)
        }
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
