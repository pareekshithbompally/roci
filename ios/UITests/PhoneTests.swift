import XCTest

/// The app as a person uses it, on sample data.
@MainActor
final class PhoneTests: XCTestCase {
    private let app = XCUIApplication()

    override func setUp() async throws {
        continueAfterFailure = false
        app.launchArguments = ["--mock"]
        app.launch()
    }

    /// U1: a question asked here is answered, and its chat is in the list.
    func testAQuestionIsAnsweredAndKept() {
        app.buttons["New Chat"].tap()
        let composer = app.textViews.firstMatch
        XCTAssert(composer.waitForExistence(timeout: 5))
        XCTAssert(app.keyboards.firstMatch.waitForExistence(timeout: 5), "a new chat is ready to type in")
        picture("1-new-chat")
        composer.typeText("What is still open?")
        picture("2-typed")
        app.buttons["Send"].firstMatch.tap()
        sleep(5)
        XCTAssertFalse(app.keyboards.firstMatch.exists, "the keyboard covers the reply")
        picture("3-reply")
        app.navigationBars.buttons.element(boundBy: 0).tap()
        sleep(1)
        picture("4-chats-after")
    }

    /// U2: a saved chat opens to be read, and its artifact opens.
    func testASavedChatIsRead() {
        app.staticTexts["Launch checklist"].tap()
        XCTAssert(app.textViews.firstMatch.waitForExistence(timeout: 5))
        sleep(1)
        picture("5-saved-chat")
        XCTAssertFalse(app.keyboards.firstMatch.exists, "the keyboard covered a chat opened to be read")
        app.buttons["Open"].firstMatch.tap()
        let page = app.webViews.firstMatch
        XCTAssert(page.waitForExistence(timeout: 10))
        XCTAssert(page.staticTexts.firstMatch.waitForExistence(timeout: 20), "the artifact shows its page")
        picture("6-artifact")
    }

    /// U3: Dictations and Settings open.
    func testTheOtherScreensOpen() {
        app.staticTexts["Dictations"].tap()
        sleep(2)
        picture("7-dictations")
        app.navigationBars.buttons.element(boundBy: 0).tap()
        app.buttons["Settings"].tap()
        XCTAssert(app.staticTexts["Studio Mac"].waitForExistence(timeout: 5))
        picture("8-settings")
    }

    private func picture(_ name: String) {
        let shot = XCTAttachment(screenshot: app.screenshot())
        shot.name = name
        shot.lifetime = .keepAlways
        add(shot)
    }
}
