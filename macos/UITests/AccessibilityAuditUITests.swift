import XCTest

/// Apple's accessibility audit on each screen of the app on MockClient: contrast, clipped text, hit areas, labels.
final class AccessibilityAuditUITests: XCTestCase {
    @MainActor private func launch() -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["--mock", "--still"]
        app.launch()
        XCTAssertTrue(app.windows.firstMatch.waitForExistence(timeout: 10))
        return app
    }

    @MainActor func testLanding() throws {
        try launch().audit()
    }

    @MainActor func testSettings() throws {
        let app = launch()
        app.typeKey(",", modifierFlags: .command)
        try app.audit()
    }

    @MainActor func testPalette() throws {
        let app = launch()
        app.typeKey("k", modifierFlags: .command)
        try app.audit()
    }
}
