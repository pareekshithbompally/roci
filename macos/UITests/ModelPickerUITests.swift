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

        let picker = app.menuButtons["GPT-4.1 mini"]
        XCTAssertTrue(picker.waitForExistence(timeout: 10))
        picker.click()

        let shot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        shot.name = "model-menu"
        shot.lifetime = .keepAlways
        add(shot)

        for _ in 0..<Self.stepsToFourthModel { app.typeKey(.downArrow, modifierFlags: []) }
        app.typeKey(.return, modifierFlags: [])
        XCTAssertTrue(app.menuButtons["Claude Sonnet 4.5"].waitForExistence(timeout: 5))
    }

    private static let stepsToFourthModel = 4
}
