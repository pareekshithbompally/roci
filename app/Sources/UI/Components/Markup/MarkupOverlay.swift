#if os(macOS)
    import AppKit

    /// What is shown over the pages and never written: cited words, the selected mark's frame and a mark still being drawn.
    final class MarkupOverlay: NSView {
        private let cited = CAShapeLayer()
        private let selection = CAShapeLayer()
        private let handle = CAShapeLayer()
        private let draft = CAShapeLayer()

        override init(frame: NSRect) {
            super.init(frame: frame)
            wantsLayer = true
            autoresizingMask = [.width, .height]
            for line in [cited, selection, handle, draft] {
                line.fillColor = nil
                layer?.addSublayer(line)
            }
            cited.fillColor = Palette.paperHighlight.cgColor
            draft.lineCap = .round
            draft.lineJoin = .round
            selection.lineWidth = Spacing.pixel
        }

        @available(*, unavailable) required init?(coder: NSCoder) { nil }

        /// Clicks go to the pages under it.
        override func hitTest(_ point: NSPoint) -> NSView? { nil }

        /// Highlights the words a chat's source points at, a box to a line; empty takes it away.
        func highlight(_ lines: [CGRect]) {
            draw {
                let path = CGMutablePath()
                path.addRects(lines)
                cited.path = path
            }
        }

        /// Frames `box` (nil: nothing is selected), with its corner to resize by.
        func frame(_ box: CGRect?, corner: CGRect?) {
            draw {
                let accent = NSColor.controlAccentColor.cgColor
                selection.path = box.map { CGPath(rect: $0, transform: nil) }
                selection.strokeColor = accent
                handle.path = corner.map { CGPath(rect: $0, transform: nil) }
                handle.fillColor = accent
            }
        }

        /// Shows the mark being drawn; nil takes it away.
        func sketch(_ path: CGPath?, stroke: NSColor? = nil, fill: NSColor? = nil, width: CGFloat = .zero) {
            draw {
                draft.path = path
                draft.strokeColor = stroke?.cgColor
                draft.fillColor = fill?.cgColor
                draft.lineWidth = width
            }
        }

        /// The marks follow the pointer: a layer's own easing would lag behind it.
        private func draw(_ change: () -> Void) {
            CATransaction.begin()
            CATransaction.setDisableActions(true)
            change()
            CATransaction.commit()
        }
    }
#endif
