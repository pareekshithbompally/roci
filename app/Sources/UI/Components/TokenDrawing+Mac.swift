#if os(macOS)
    import AppKit
    import SwiftUI

    extension TokenDrawing {
        static var symbolColumn: CGFloat { IconSize.small }

        /// Drawn each time it shows, so it follows light and dark.
        func makeImage() -> NSImage {
            let image = NSImage(size: size, flipped: false) { bounds in
                draw(in: bounds)
                return true
            }
            image.cacheMode = .never
            image.accessibilityDescription = title.string
            return image
        }

        private func draw(in bounds: CGRect) {
            Palette.appKit(Palette.pressed).setFill()
            NSBezierPath(roundedRect: bounds, xRadius: Radius.small, yRadius: Radius.small).fill()
            drawSymbol(in: CGRect(x: Spacing.xSmall, y: .zero, width: Self.symbolColumn, height: bounds.height))
            let start = CGPoint(x: Self.titleStart, y: Self.descent)
            title.draw(with: CGRect(origin: start, size: CGSize(width: titleWidth, height: bounds.height)))
        }

        private func drawSymbol(in column: CGRect) {
            let look = NSImage.SymbolConfiguration(textStyle: .callout)
                .applying(NSImage.SymbolConfiguration(paletteColors: [Palette.appKitSecondaryText]))
            let named = NSImage(systemSymbolName: symbol, accessibilityDescription: nil)
            guard let glyph = named?.withSymbolConfiguration(look) else { return }
            let corner = CGPoint(x: column.midX - glyph.size.width / 2, y: column.midY - glyph.size.height / 2)
            glyph.draw(in: CGRect(origin: corner, size: glyph.size))
        }
    }
#endif
