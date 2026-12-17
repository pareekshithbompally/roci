import XCTest

extension XCUIApplication {
    /// Apple's accessibility audit on what is on screen.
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
