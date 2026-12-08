import AppKit
import CoreGraphics
import Foundation
import ScreenCaptureKit

/// Screenshots to attach: the whole screen or one window, captured by ScreenCaptureKit and saved as a PNG.
enum ScreenCapture {
    /// A window that can be captured, as the menu names it.
    struct Window: Identifiable, Hashable {
        let id: CGWindowID
        let title: String
    }

    /// The other apps' windows on screen; none until screen recording is allowed, so the menu never asks by itself.
    static func listWindows() async -> [Window] {
        guard CGPreflightScreenCaptureAccess(),
            let content = try? await SCShareableContent.excludingDesktopWindows(true, onScreenWindowsOnly: true)
        else { return [] }
        let own = Bundle.main.bundleIdentifier
        return content.windows.compactMap { window in
            guard let app = window.owningApplication, app.bundleIdentifier != own, window.windowLayer == 0 else {
                return nil
            }
            let title = [app.applicationName, window.title].compactMap { $0 }.filter { !$0.isEmpty }
            return Window(id: window.windowID, title: title.joined(separator: " — "))
        }
    }

    /// Captures `window`, or the main display when nil; returns the PNG's file.
    static func capture(_ window: Window?) async throws -> URL {
        let content = try await SCShareableContent.excludingDesktopWindows(true, onScreenWindowsOnly: true)
        let filter: SCContentFilter
        if let window {
            guard let target = content.windows.first(where: { $0.windowID == window.id }) else {
                throw CocoaError(.fileNoSuchFile)
            }
            filter = SCContentFilter(desktopIndependentWindow: target)
        } else {
            guard let display = content.displays.first(where: { $0.displayID == CGMainDisplayID() }) else {
                throw CocoaError(.fileNoSuchFile)
            }
            filter = SCContentFilter(display: display, excludingWindows: [])
        }
        let configuration = SCStreamConfiguration()
        configuration.width = Int(filter.contentRect.width * CGFloat(filter.pointPixelScale))
        configuration.height = Int(filter.contentRect.height * CGFloat(filter.pointPixelScale))
        let image = try await SCScreenshotManager.captureImage(contentFilter: filter, configuration: configuration)
        guard let png = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:]) else {
            throw CocoaError(.fileWriteUnknown)
        }
        let url = FileManager.default.temporaryDirectory
            .appending(path: "Screenshot \(UUID().uuidString.prefix(8)).png")
        try png.write(to: url)
        return url
    }
}
