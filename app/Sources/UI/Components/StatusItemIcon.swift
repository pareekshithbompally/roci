#if os(macOS)
    import AppKit
    import SwiftUI

    /// The menu bar icon as the old app drew it: a template mark; while recording, the bar's text colour and a red dot.
    @MainActor
    public enum StatusItemIcon {
        public static let idle: NSImage = mark()

        public static let recording: NSImage = {
            let template = mark()
            let size = template.size
            let image = NSImage(size: size, flipped: false) { rect in
                template.draw(in: rect)
                NSColor.labelColor.setFill()
                rect.fill(using: .sourceAtop)
                let diameter = (size.height * Layout.recordingDotRatio).rounded()
                let dot = NSRect(x: rect.maxX - diameter, y: rect.minY, width: diameter, height: diameter)
                let context = NSGraphicsContext.current
                context?.compositingOperation = .clear
                let gap = Layout.recordingDotGap
                NSBezierPath(ovalIn: dot.insetBy(dx: -gap, dy: -gap)).fill()
                context?.compositingOperation = .sourceOver
                Palette.appKitRecording.setFill()
                NSBezierPath(ovalIn: dot).fill()
                return true
            }
            image.isTemplate = false
            image.cacheMode = .never
            return image
        }()

        /// A coloured status dot for a menu row (menus draw SwiftUI symbols in one colour), its colour resolved as it draws.
        public static func dot(_ state: StatusDot) -> NSImage {
            dots[state] ?? NSImage()
        }

        private static let dots: [StatusDot: NSImage] = Dictionary(
            uniqueKeysWithValues: StatusDot.allCases.map { state in
                let side = Layout.menuDotSize
                let image = NSImage(size: NSSize(width: side, height: side), flipped: false) { rect in
                    state.color.setFill()
                    NSBezierPath(ovalIn: rect).fill()
                    return true
                }
                image.cacheMode = .never
                return (state, image)
            })

        private static func mark() -> NSImage {
            let renderer = ImageRenderer(content: AppMark(size: Layout.statusIconHeight, tint: Palette.primaryText))
            renderer.scale = NSScreen.main?.backingScaleFactor ?? 2
            let image = renderer.nsImage ?? NSImage()
            image.size = NSSize(width: Layout.statusIconHeight, height: Layout.statusIconHeight)
            image.isTemplate = true
            return image
        }
    }

    /// A status a menu row's dot shows: working, getting ready, or not working.
    public enum StatusDot: CaseIterable, Sendable {
        case on, starting, off

        var color: NSColor {
            switch self {
            case .on: Palette.appKitSuccess
            case .starting: Palette.appKitSecondaryText
            case .off: Palette.appKitRecording
            }
        }
    }
#endif
