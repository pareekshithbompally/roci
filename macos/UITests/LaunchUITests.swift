import XCTest

/// The app launches on `MockClient` (`--mock`) and shows its main window.
final class LaunchUITests: XCTestCase {
    @MainActor func testLaunchesOnMockClient() throws {
        let app = XCUIApplication()
        app.launchArguments = ["--mock"]
        app.launch()
        XCTAssertTrue(app.windows.firstMatch.waitForExistence(timeout: 10))
    }
}
