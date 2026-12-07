import XCTest

/// Settings flows on the real backend over a fresh test folder (`--backend-temp`): what the user saves is still there
/// after a relaunch, and a refused change says why. No network, no keys.
final class SettingsUITests: XCTestCase {
    private var folder: URL!

    override func setUp() {
        continueAfterFailure = false
        folder = FileManager.default.temporaryDirectory.appending(path: "roci-ui-\(UUID().uuidString)")
    }

    override func tearDown() {
        try? FileManager.default.removeItem(at: folder)
    }

    // T1: a vocabulary term the user adds is saved, shown in the table, and still there after a relaunch.
    @MainActor func testVocabularyTermSurvivesRelaunch() throws {
        var app = launch()
        openVocabulary(app)
        app.buttons["Add Term"].click()
        let field = app.textFields["term-field"]
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        field.click()
        field.typeText("Context7")
        app.sheets.buttons["Add"].click()
        XCTAssertTrue(app.staticTexts["Context7"].waitForExistence(timeout: 5))

        app.terminate()
        app = launch()
        openVocabulary(app)
        XCTAssertTrue(app.staticTexts["Context7"].waitForExistence(timeout: 10))
    }

    // T2: Add Server refuses a plain-http address on another computer, says why, and keeps the sheet open.
    @MainActor func testAddServerRefusesPlainHttpOnAnotherComputer() throws {
        let app = launch()
        openPane("providers", in: app)
        app.buttons["Add Server"].firstMatch.click()
        let field = app.textFields["add-server-address"]
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        field.click()
        field.typeKey("a", modifierFlags: .command)
        field.typeText("http://example.com:11434")
        app.sheets.buttons["Add Server"].click()
        let refusal = app.staticTexts.containing(
            NSPredicate(format: "value CONTAINS %@", "needs an https:// address"))
        XCTAssertTrue(refusal.firstMatch.waitForExistence(timeout: 5))
        XCTAssertTrue(field.exists)
    }

    // T3: Apple's accessibility audit on each Settings pane over the real backend.
    @MainActor func testEachPanePassesTheAccessibilityAudit() throws {
        let app = launch()
        for pane in ["general", "providers", "defaultModels", "personalization", "mcp", "notifications", "storage"] {
            openPane(pane, in: app)
            try app.audit()
        }
    }

    // T4: a link opened from outside the app (Shortcuts, a browser) runs its action: `<scheme>://settings` opens
    // Settings in the one window.
    @MainActor func testSettingsLinkOpensSettings() throws {
        let app = launch()
        app.open(try XCTUnwrap(URL(string: "roci://settings")))
        XCTAssertTrue(app.buttons["settings-pane-providers"].waitForExistence(timeout: 10))
        XCTAssertEqual(app.windows.count, 1)
    }

    @MainActor private func launch() -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["--backend-temp", folder.path, "--still"]
        app.launch()
        XCTAssertTrue(app.windows.firstMatch.waitForExistence(timeout: 20))
        return app
    }

    @MainActor private func openPane(_ pane: String, in app: XCUIApplication) {
        if !app.buttons["settings-pane-\(pane)"].exists { app.typeKey(",", modifierFlags: .command) }
        let button = app.buttons["settings-pane-\(pane)"]
        XCTAssertTrue(button.waitForExistence(timeout: 10))
        button.click()
    }

    @MainActor private func openVocabulary(_ app: XCUIApplication) {
        openPane("personalization", in: app)
        // The row shows its term count once there are terms ("Vocabulary, 1").
        let link = app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", "Vocabulary")).firstMatch
        XCTAssertTrue(link.waitForExistence(timeout: 10))
        link.click()
        XCTAssertTrue(app.buttons["Add Term"].waitForExistence(timeout: 10))
    }
}
