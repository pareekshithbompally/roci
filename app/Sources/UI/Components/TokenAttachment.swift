import SwiftUI

/// A token as the text holds it: one attachment character.
final class TokenAttachment: NSTextAttachment {
    let token: TextToken

    @MainActor init(_ token: TextToken) {
        self.token = token
        super.init(data: nil, ofType: nil)
        let drawn = TokenDrawing(token)
        image = drawn.makeImage()
        // Exactly the line's own height, so a token never moves the lines.
        bounds = CGRect(origin: CGPoint(x: .zero, y: -TokenDrawing.descent), size: drawn.size)
    }

    required init?(coder: NSCoder) { nil }
}
