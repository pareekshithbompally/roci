import XCTest

/// The composer's model menu on MockClient's demo models (`--mock`): OpenAI's GPT-4.1 mini (chosen), GPT-4.1,
/// o4-mini, then Anthropic's Claude Sonnet 4.5 and Haiku 4.5, then Gemini needing setup.
final class ModelPickerUITests: XCTestCase {
    /// Each model is one menu item, its facts line part of it: four steps down from the top land on the fourth model,
    /// past the provider headers, and Return chooses it.
    @MainActor func testEachModelIsOneItem() throws {
        let app = XCUIApplication()
        app.launchArguments = ["--mock", "--still"]
        app.launch()

        // The menu itself; AppKit also exposes the logo in its label as a small child carrying the same name.
        let picker = app.menuButtons["Model"].firstMatch
        XCTAssertTrue(picker.waitForExistence(timeout: 10))
        XCTAssertEqual(picker.value as? String, "GPT-4.1 mini")
        picker.click()

        let shot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        shot.name = "model-menu"
        shot.lifetime = .keepAlways
        add(shot)

        for _ in 0..<Self.stepsToFourthModel { app.typeKey(.downArrow, modifierFlags: []) }
        app.typeKey(.return, modifierFlags: [])
        let chosen = expectation(for: NSPredicate(format: "value == %@", "Claude Sonnet 4.5"), evaluatedWith: picker)
        wait(for: [chosen], timeout: 5)
    }

    private static let stepsToFourthModel = 4
}
