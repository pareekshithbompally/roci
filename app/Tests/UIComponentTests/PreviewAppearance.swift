import AppKit

extension PreviewTests {
    /// The approved images are in light mode, whatever the Mac running the tests is in.
    override class func setUp() {
        MainActor.assumeIsolated { NSApplication.shared.appearance = NSAppearance(named: .aqua) }
    }
}
