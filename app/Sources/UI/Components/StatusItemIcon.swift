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

    private static func mark() -> NSImage {
        let renderer = ImageRenderer(content: AppMark(size: Layout.statusIconHeight, tint: Palette.primaryText))
        renderer.scale = NSScreen.main?.backingScaleFactor ?? 2
        let image = renderer.nsImage ?? NSImage()
        image.size = NSSize(width: Layout.statusIconHeight, height: Layout.statusIconHeight)
        image.isTemplate = true
        return image
    }
}
