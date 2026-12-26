#if os(macOS)
    import AppKit
    import CoreGraphics
    import Foundation
    import ScreenCaptureKit
    import SwiftUI
    import UI

    /// Screenshots to attach: the whole screen or one window, captured by ScreenCaptureKit and saved as a PNG.
    enum ScreenCapture {
        /// An app's front window, as the menu shows it.
        struct Window: Identifiable, Hashable {
            let id: CGWindowID
            let app: String
            let processID: pid_t

            /// The app's own icon at a menu row's size.
            @MainActor var icon: NSImage? {
                guard let icon = NSRunningApplication(processIdentifier: processID)?.icon?.copy() as? NSImage else {
                    return nil
                }
                icon.size = NSSize(width: IconSize.small, height: IconSize.small)
                return icon
            }
        }

        /// One window per other app on screen; none until screen recording is allowed, so the menu never asks by itself.
        static func listWindows() async -> [Window] {
            guard CGPreflightScreenCaptureAccess(),
                let content = try? await SCShareableContent.excludingDesktopWindows(true, onScreenWindowsOnly: true)
            else { return [] }
            let own = Bundle.main.bundleIdentifier
            let ranks = frontToBack()
            // A window without a title is an app's last choice: it is often a hidden helper.
            let place = { (window: SCWindow) in
                (window.title?.isEmpty == false ? 0 : 1, ranks[window.windowID, default: .max])
            }
            let windows = content.windows.filter { $0.windowLayer == 0 }.sorted { place($0) < place($1) }
            var seen: Set<pid_t> = []
            return windows.compactMap { window in
                guard let app = window.owningApplication, app.bundleIdentifier != own, !app.applicationName.isEmpty,
                    seen.insert(app.processID).inserted
                else { return nil }
                return Window(id: window.windowID, app: app.applicationName, processID: app.processID)
            }
        }

        /// Each on-screen window's place from the front, which ScreenCaptureKit doesn't promise.
        private static func frontToBack() -> [CGWindowID: Int] {
            let options: CGWindowListOption = [.optionOnScreenOnly, .excludeDesktopElements]
            let listed = CGWindowListCopyWindowInfo(options, kCGNullWindowID) as? [[String: Any]] ?? []
            let ids = listed.compactMap { $0[kCGWindowNumber as String] as? CGWindowID }
            return Dictionary(zip(ids, ids.indices), uniquingKeysWith: min)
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
#endif
