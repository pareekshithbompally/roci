import XCTest

extension XCUIApplication {
    /// Apple's accessibility audit on what is on screen. A real issue fails the test. When macOS's audit service doesn't
    /// answer in time (it times out on Apple's own apps too on macOS 27.2.1 with Xcode 27.2), the test is skipped with
    /// that reason rather than reported as an app failure (docs/testing.md: a hung test is skipped with its reason).
    @MainActor func audit() throws {
        do {
            try performAccessibilityAudit()
        } catch let error as NSError
            where error.domain == "com.apple.xcode.xctest.accessibilityAudit" && error.code == Self.auditTimedOut
        {
            throw XCTSkip("macOS's accessibility audit service didn't answer in time: \(error.localizedDescription)")
        }
    }

    /// XCTest's code for an audit that didn't finish in time.
    private static let auditTimedOut = -56
}
