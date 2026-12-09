import AppKit
import QuickLookThumbnailing

/// Small images of files for tiles, drawn by Quick Look off the main thread and kept in memory (nothing is written).
@MainActor
public final class Thumbnails {
    public static let shared = Thumbnails()
    private let cache = NSCache<NSURL, NSImage>()

    /// The file at `url` drawn to fit `side` points square, at the screen's scale; nil when Quick Look can't draw it.
    public func image(of url: URL, side: CGFloat) async -> NSImage? {
        if let cached = cache.object(forKey: url as NSURL) { return cached }
        let request = QLThumbnailGenerator.Request(
            fileAt: url, size: CGSize(width: side, height: side), scale: NSScreen.main?.backingScaleFactor ?? 2,
            representationTypes: .thumbnail)
        guard let made = try? await QLThumbnailGenerator.shared.generateBestRepresentation(for: request) else {
            return nil
        }
        cache.setObject(made.nsImage, forKey: url as NSURL)
        return made.nsImage
    }
}
