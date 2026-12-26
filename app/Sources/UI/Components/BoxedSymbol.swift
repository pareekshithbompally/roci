import SwiftUI

/// An SF Symbol in the glyph box: at its own type size.
public struct BoxedSymbol: View {
    private let systemImage: String
    @ScaledSize(limit: Layout.controlGrowth) private var type = IconSize.glyphType
    @ScaledSize(limit: Layout.controlGrowth) private var box = IconSize.glyphBox

    public init(_ systemImage: String) {
        self.systemImage = systemImage
    }

    public var body: some View {
        ViewThatFits {
            Image(systemName: systemImage)
                .font(.system(size: type, weight: SymbolWeight.line))
            Image(systemName: systemImage)
                .resizable()
                .fontWeight(SymbolWeight.line)
                .scaledToFit()
        }
        .frame(width: box, height: box)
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
