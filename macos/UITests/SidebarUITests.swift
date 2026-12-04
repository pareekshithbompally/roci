import XCTest

/// The sidebar on MockClient (`--mock`): the mark and Search fixed above the scrolling list, Settings fixed below;
/// in Settings, Back to App takes Search's place and Esc leaves.
final class SidebarUITests: XCTestCase {
    @MainActor func testFixedPartsAndSettings() throws {
        let app = XCUIApplication()
        app.launchArguments = ["--mock", "--still"]
        app.launch()
        XCTAssertTrue(button(app, "Search").waitForExistence(timeout: 10))
        XCTAssertTrue(app.buttons["Settings"].exists)
        XCTAssertTrue(app.buttons["New Chat"].exists)
        attach(app, "sidebar")

        button(app, "Upcoming").click()
        XCTAssertTrue(app.staticTexts["This screen comes next."].waitForExistence(timeout: 5))
        attach(app, "upcoming")

        app.buttons["Settings"].click()
        XCTAssertTrue(button(app, "Back to App").waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["New Chat"].exists)
        attach(app, "sidebar-settings")

        button(app, "General").click()
        XCTAssertTrue(app.staticTexts["Appearance"].waitForExistence(timeout: 5))
        attach(app, "settings-general")

        app.typeKey(.escape, modifierFlags: [])
        XCTAssertTrue(button(app, "Search").waitForExistence(timeout: 5))
    }

    /// A sidebar row's button by the start of its label (a row's key hint follows its title: "Search, ⌘, K").
    @MainActor private func button(_ app: XCUIApplication, _ title: String) -> XCUIElement {
        app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", title)).firstMatch
    }

    @MainActor private func attach(_ app: XCUIApplication, _ name: String) {
        let shot = XCTAttachment(screenshot: app.windows.firstMatch.screenshot())
        shot.name = name
        shot.lifetime = .keepAlways
        add(shot)
    }
}
