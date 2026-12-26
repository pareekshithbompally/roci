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
        picture("01-new-chat")
        composer.typeText("What is still open?")
        app.buttons["Send"].firstMatch.tap()
        XCTAssert(app.buttons["Stop"].firstMatch.waitForExistence(timeout: 5))
        XCTAssertFalse(app.keyboards.firstMatch.exists, "the keyboard covers the reply")
        picture("02-reply-arriving")
        XCTAssert(app.buttons["Send"].firstMatch.waitForExistence(timeout: 40), "the reply ends")
        app.swipeUp()
        app.swipeUp()
        picture("03-reply-done")
        app.buttons["More"].firstMatch.tap()
        picture("04-more")
        app.buttons["Turn Usage"].firstMatch.tap()
        XCTAssert(app.navigationBars["Turn Usage"].waitForExistence(timeout: 5))
        picture("05-usage")
        app.navigationBars["Turn Usage"].buttons.firstMatch.tap()
        app.navigationBars.buttons.element(boundBy: 0).tap()
        XCTAssert(app.staticTexts["What is still open?"].waitForExistence(timeout: 5))
        picture("06-chats")
    }

    /// U2: a saved chat opens to be read: its box is one line, its artifact opens, and what it did opens step by step.
    func testASavedChatIsRead() {
        openSavedChat()
        XCTAssertFalse(app.keyboards.firstMatch.exists, "the keyboard covered a chat opened to be read")
        let closed = app.textViews.firstMatch.frame
        picture("07-saved-chat")
        app.swipeDown()
        app.buttons.matching(NSPredicate(format: "label CONTAINS 'Used 2 tools'")).firstMatch.tap()
        XCTAssert(app.navigationBars["Activity"].waitForExistence(timeout: 5), "the work opens in the sheet")
        picture("08-activity")
        app.buttons.matching(NSPredicate(format: "label CONTAINS 'Searched meetings'")).firstMatch.tap()
        XCTAssert(app.navigationBars.buttons["Activity"].waitForExistence(timeout: 5), "a step has its own page")
        picture("09-activity-step")
        app.navigationBars.buttons["Activity"].tap()
        app.navigationBars["Activity"].buttons.firstMatch.tap()
        app.textViews.firstMatch.tap()
        XCTAssert(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        sleep(1)
        XCTAssertLessThan(app.textViews.firstMatch.frame.minX, closed.minX, "the box opens when it is tapped")
        let copy = app.buttons["Copy message"].firstMatch
        XCTAssertGreaterThanOrEqual(copy.frame.minX, .zero, "the conversation keeps its margin")
        picture("10-box-open")
    }

    /// U3: holding a sent message offers its actions; an artifact opens at the phone's width.
    func testAMessageIsHeldAndAnArtifactOpens() {
        openSavedChat()
        app.staticTexts["And how compound interest grows?"].press(forDuration: 1.2)
        XCTAssert(app.buttons["Select Text"].waitForExistence(timeout: 5))
        picture("11-message-held")
        app.buttons["Select Text"].tap()
        XCTAssert(app.navigationBars["Select Text"].waitForExistence(timeout: 5))
        app.navigationBars["Select Text"].buttons.firstMatch.tap()
        app.buttons["Open"].firstMatch.tap()
        let page = app.webViews.firstMatch
        XCTAssert(page.waitForExistence(timeout: 10))
        XCTAssert(page.staticTexts.firstMatch.waitForExistence(timeout: 20), "the artifact shows its page")
        picture("12-artifact")
    }

    /// U4: + opens the sheet; a group of tools is a page in it, and its switches stay put.
    func testTheAddSheetDrillsDown() {
        app.buttons["New Chat"].tap()
        XCTAssert(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        app.buttons["Add"].firstMatch.tap()
        XCTAssert(app.navigationBars["Add"].waitForExistence(timeout: 5))
        picture("13-add")
        app.navigationBars["Add"].swipeUp()
        app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Create'")).firstMatch.tap()
        let all = app.switches.firstMatch
        XCTAssert(all.waitForExistence(timeout: 5))
        picture("14-tools")
        let before = all.value as? String
        all.switches.firstMatch.tap()
        sleep(1)
        XCTAssertNotEqual(all.value as? String, before, "a switch flips in its page")
    }

    /// U5: Dictations and Settings open, and pulling a list down refreshes it.
    func testTheOtherScreensOpenAndRefresh() {
        pull()
        app.staticTexts["Dictations"].tap()
        XCTAssert(app.navigationBars["Dictations"].waitForExistence(timeout: 5))
        picture("15-dictations")
        pull()
        app.navigationBars.buttons.element(boundBy: 0).tap()
        app.buttons["Settings"].tap()
        XCTAssert(app.staticTexts["Studio Mac"].waitForExistence(timeout: 5))
        picture("16-settings")
        pull()
    }

    /// U6: a saved chat is written in, sent and written in again; the keyboard comes and goes and the app stays live.
    func testASavedChatIsWrittenInAgainAndAgain() {
        openSavedChat()
        for question in ["Who owns the docs?", "And the beta?"] {
            let composer = app.textViews.firstMatch
            composer.tap()
            XCTAssert(app.keyboards.firstMatch.waitForExistence(timeout: 5))
            composer.typeText(question)
            let send = app.buttons["Send"].firstMatch
            XCTAssert(send.isEnabled, "words typed can be sent")
            picture("17-typed")
            send.tap()
            XCTAssert(app.buttons["Stop"].firstMatch.waitForExistence(timeout: 5))
            XCTAssert(app.keyboards.firstMatch.waitForNonExistence(timeout: 5), "sending puts the keyboard down")
            XCTAssert(app.buttons["Send"].firstMatch.waitForExistence(timeout: 40), "the reply ends")
        }
    }

    /// U7: every question typed on the keyboard goes to the top, the first and each one after.
    func testEveryTypedQuestionGoesToTheTop() {
        openSavedChat()
        for question in ["who", "docs", "beta"] {
            // The last from further up the chat.
            if question == "beta" { app.swipeDown() }
            app.textViews["chat.composer"].firstMatch.tap()
            XCTAssert(app.keyboards.firstMatch.waitForExistence(timeout: 5))
            // Pressed, not `typeText`: that puts the keyboard away by itself on iOS 27.
            for letter in question {
                let keys = app.keyboards.keys
                let small = keys[String(letter)]
                (small.exists ? small : keys[letter.uppercased()]).tap()
            }
            app.buttons["chat.send"].firstMatch.tap()
            sleep(2)
            let sent = app.staticTexts.matching(NSPredicate(format: "label ==[c] %@", question)).firstMatch
            let bar = app.navigationBars.firstMatch.frame.maxY
            XCTAssertLessThan(sent.frame.minY - bar, 80, "“\(question)” stayed down the page")
            let stop = app.buttons["Stop"].firstMatch
            if stop.exists { stop.tap() }
            XCTAssert(app.buttons["Send"].firstMatch.waitForExistence(timeout: 40))
        }
    }

    private func openSavedChat() {
        app.staticTexts["Launch checklist"].tap()
        XCTAssert(app.textViews.firstMatch.waitForExistence(timeout: 5))
        sleep(1)
    }

    private func pull() {
        let top = app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.35))
        let low = app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.8))
        top.press(forDuration: 0.05, thenDragTo: low, withVelocity: .slow, thenHoldForDuration: 0.6)
        sleep(2)
    }

    private func picture(_ name: String) {
        let shot = XCTAttachment(screenshot: app.screenshot())
        shot.name = name
        shot.lifetime = .keepAlways
        add(shot)
    }
}
