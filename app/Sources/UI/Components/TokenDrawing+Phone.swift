#if os(iOS)
    import SwiftUI
    import UIKit

    extension TokenDrawing {
        static var symbolColumn: CGFloat { UIFontMetrics(forTextStyle: .body).scaledValue(for: IconSize.small) }

        /// Drawn in the light or dark look current now; the text view draws its tokens again when that changes.
        func makeImage() -> UIImage {
            UIGraphicsImageRenderer(size: size).image { _ in draw(in: CGRect(origin: .zero, size: size)) }
        }

        private func draw(in bounds: CGRect) {
            Palette.appKit(Palette.pressed).setFill()
            UIBezierPath(roundedRect: bounds, cornerRadius: Radius.small).fill()
            drawSymbol(in: CGRect(x: Spacing.xSmall, y: .zero, width: Self.symbolColumn, height: bounds.height))
            // Set from its baseline, which is the line's own.
            let baseline = CGPoint(x: Self.titleStart, y: bounds.height - Self.descent)
            title.draw(
                with: CGRect(origin: baseline, size: CGSize(width: titleWidth, height: bounds.height)), options: [],
                context: nil)
        }

        private func drawSymbol(in column: CGRect) {
            let look = UIImage.SymbolConfiguration(textStyle: .callout)
            let named = UIImage(systemName: symbol, withConfiguration: look)
            guard let glyph = named?.withTintColor(Palette.appKitSecondaryText, renderingMode: .alwaysOriginal) else {
                return
            }
            glyph.draw(at: CGPoint(x: column.midX - glyph.size.width / 2, y: column.midY - glyph.size.height / 2))
        }
    }
#endif
