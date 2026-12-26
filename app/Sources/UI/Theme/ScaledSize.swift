import SwiftUI

/// A size token that grows with the iPhone's text size, to `limit` times itself; the Mac's stays as it is.
@propertyWrapper public struct ScaledSize: DynamicProperty {
    /// Of a hundred, as a scaled one is rounded to whole points.
    @ScaledMetric(relativeTo: .body) private var percent: CGFloat = 100
    private let size: CGFloat
    private let limit: CGFloat

    public init(wrappedValue size: CGFloat, limit: CGFloat = .infinity) {
        self.size = size
        self.limit = limit
    }

    public var wrappedValue: CGFloat { size * min(percent / 100, limit) }
}

extension View {
    /// The column a row's leading glyph sits in, as wide as its text size needs, so titles line up beside it.
    public func glyphColumn(_ width: CGFloat = IconSize.rowGlyph) -> some View { modifier(GlyphColumn(width: width)) }
}

private struct GlyphColumn: ViewModifier {
    @ScaledSize private var width: CGFloat

    init(width: CGFloat) {
        _width = ScaledSize(wrappedValue: width)
    }

    func body(content: Content) -> some View { content.frame(width: width) }
}
