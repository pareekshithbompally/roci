import ApplicationServices
import CoreGraphics
import Foundation

/// The two grants pasting into another app needs, as Hex reads them (`anomalyco/hex`
/// `src/desktop/permission_guide.rs`): Accessibility, and on macOS 27.3 and later the separate right to post key
/// events (System & App Protection Override), which Accessibility no longer covers there.
enum InsertionAccess {
    /// macOS 27.3 split posting key events out of Accessibility.
    static var postingIsSeparate: Bool {
        ProcessInfo.processInfo.isOperatingSystemAtLeast(
            OperatingSystemVersion(majorVersion: 27, minorVersion: 3, patchVersion: 0))
    }

    static var accessibility: Bool { AXIsProcessTrusted() }

    /// Posting keys is allowed: the Accessibility grant before 27.3, its own grant from 27.3. A fresh grant can read
    /// as refused until the app restarts.
    static var posting: Bool { postingIsSeparate ? CGPreflightPostEventAccess() : AXIsProcessTrusted() }

    /// Both are granted: a paste may touch the clipboard.
    static var granted: Bool { accessibility && posting }

    /// Shows macOS's Accessibility request, which leads to System Settings; true when already granted.
    @discardableResult
    static func requestAccessibility() -> Bool {
        // `kAXTrustedCheckOptionPrompt`'s value, written out: the global isn't concurrency-safe in Swift 6.
        AXIsProcessTrustedWithOptions(["AXTrustedCheckOptionPrompt": true] as CFDictionary)
    }

    /// Shows macOS's request to post key events (27.3 and later); true when already granted.
    @discardableResult
    static func requestPosting() -> Bool {
        postingIsSeparate ? CGRequestPostEventAccess() : requestAccessibility()
    }
}
