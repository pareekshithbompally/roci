import QuickLookThumbnailing
import SwiftUI

/// Pictures of files at a given size, drawn by Quick Look off the main thread and kept in memory.
@MainActor
public final class Thumbnails {
    public static let shared = Thumbnails()
    private let cache = NSCache<NSString, PlatformImage>()

    /// The file at `url` drawn to fit `side` points square, at the screen's scale; nil when Quick Look can't draw it.
    public func image(of url: URL, side: CGFloat) async -> PlatformImage? {
        let key = "\(url.path)#\(Int(side))" as NSString
        if let cached = cache.object(forKey: key) { return cached }
        let request = QLThumbnailGenerator.Request(
            fileAt: url, size: CGSize(width: side, height: side), scale: screenScale,
            representationTypes: .thumbnail)
        guard let made = try? await QLThumbnailGenerator.shared.generateBestRepresentation(for: request) else {
            return nil
        }
        cache.setObject(made.image, forKey: key)
        return made.image
    }
}

extension QLThumbnailRepresentation {
    fileprivate var image: PlatformImage {
        #if os(macOS)
            nsImage
        #else
            uiImage
        #endif
    }
}
