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
        ask()
        let composer = app.textViews.firstMatch
        XCTAssert(composer.waitForExistence(timeout: 5))
        XCTAssert(app.keyboards.firstMatch.waitForExistence(timeout: 5), "a new chat is ready to type in")
        picture("01-new-chat")
        app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.3)).tap()
        XCTAssert(
            app.keyboards.firstMatch.waitForNonExistence(timeout: 5), "a tap outside the box puts the keyboard down")
        composer.tap()
        composer.typeText("What is still open?")
        app.buttons["Send"].firstMatch.tap()
        XCTAssert(app.buttons["Stop"].firstMatch.waitForExistence(timeout: 5))
        XCTAssertFalse(app.keyboards.firstMatch.exists, "the keyboard covers the reply")
        picture("02-reply-arriving")
        XCTAssert(app.buttons["Stop"].firstMatch.waitForNonExistence(timeout: 40), "the reply ends")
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
        sleep(2)
        picture("12-artifact")
    }

    /// U4: + opens the sheet; a group of tools is a page in it, and its switches stay put.
    func testTheAddSheetDrillsDown() {
        ask()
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

    /// U20: Gallery's three kinds show, an image and an artifact open, and a dictation opens whole in a sheet that stays put.
    func testTheGalleryAndADictationOpen() {
        app.staticTexts["Gallery"].tap()
        XCTAssert(app.navigationBars["Gallery"].waitForExistence(timeout: 5))
        sleep(1)
        picture("52-gallery-images")
        app.scrollViews.firstMatch.buttons.firstMatch.tap()
        XCTAssert(app.navigationBars["Images"].waitForExistence(timeout: 5))
        picture("53-gallery-image")
        app.navigationBars.buttons.element(boundBy: 0).tap()
        app.segmentedControls.buttons["Audio"].tap()
        sleep(1)
        picture("54-gallery-audio")
        app.segmentedControls.buttons["Artifacts"].tap()
        sleep(1)
        picture("55-gallery-artifacts")
        app.staticTexts["Compound interest"].tap()
        XCTAssert(app.webViews.firstMatch.staticTexts.firstMatch.waitForExistence(timeout: 20))
        sleep(2)
        picture("57-gallery-artifact")
        app.navigationBars.buttons.element(boundBy: 0).tap()
        app.navigationBars.buttons.element(boundBy: 0).tap()
        openDictations()
        app.cells.element(boundBy: 1).tap()
        let sheet = app.navigationBars.element(boundBy: 1)
        XCTAssert(sheet.waitForExistence(timeout: 5))
        sleep(1)
        let place = sheet.frame
        picture("56-dictation-sheet")
        sleep(1)
        XCTAssertEqual(sheet.frame, place, "the sheet stays where it opened")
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
            XCTAssert(app.buttons["Stop"].firstMatch.waitForNonExistence(timeout: 40), "the reply ends")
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
            XCTAssert(stop.waitForNonExistence(timeout: 40))
        }
    }

    /// U8: Home's search finds a chat by its title and opens it.
    func testAChatIsFoundAndOpened() {
        app.buttons["Search"].firstMatch.tap()
        let field = app.searchFields.firstMatch
        XCTAssert(field.waitForExistence(timeout: 5))
        field.typeText("Launch")
        XCTAssert(app.staticTexts["Launch checklist"].waitForExistence(timeout: 5))
        picture("18-search")
        openSavedChat()
    }

    /// U9: a chat's Delete asks in the middle of the screen, says what goes, and can be left.
    func testDeletingAsksFirst() {
        app.staticTexts["Launch checklist"].press(forDuration: 1.2)
        app.buttons["Delete…"].firstMatch.tap()
        let question = app.alerts.firstMatch
        XCTAssert(question.waitForExistence(timeout: 5))
        XCTAssert(question.label.contains("Launch checklist"), "the question names the chat")
        picture("19-delete")
        question.buttons["Cancel"].tap()
        XCTAssert(app.staticTexts["Launch checklist"].waitForExistence(timeout: 5))
    }

    /// U20: with Tailscale on both, the iPhone says it works only once it has reached the Mac that way.
    func testAwayFromHomeOnceItWorks() {
        app.terminate()
        app.launchArguments = ["--mock", "--mock-tailscale"]
        app.launch()
        app.buttons["Settings"].tap()
        XCTAssert(element("Connected on this Wi-Fi").waitForExistence(timeout: 5))
        let away = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Away from Home'")).firstMatch
        XCTAssert(away.waitForExistence(timeout: 5))
        picture("49-away-row")
        away.tap()
        XCTAssert(app.staticTexts["It works away from home"].waitForExistence(timeout: 5))
        sleep(1)
        picture("50-away-works")
    }

    /// U10: Settings' rows open what they name: the away sheet, then dictation's own page.
    func testSettingsOpensItsSheets() {
        app.buttons["Settings"].tap()
        app.buttons["Set Up"].firstMatch.tap()
        XCTAssert(app.staticTexts["Use Roci anywhere"].waitForExistence(timeout: 5))
        XCTAssert(app.buttons["Get Tailscale"].exists, "the next thing to do is a tap away")
        sleep(1)
        picture("20-away")
        app.buttons["Close"].firstMatch.tap()
        app.staticTexts["Dictation"].tap()
        XCTAssert(app.staticTexts["Parakeet"].waitForExistence(timeout: 5))
        XCTAssert(app.staticTexts["Apple Speech"].exists, "Apple's model stands beside the local ones")
        picture("21-dictation-settings")
        app.buttons["Set Up Dictation"].firstMatch.tap()
        XCTAssert(app.navigationBars.element(boundBy: 1).waitForExistence(timeout: 5))
        // All of it, pulled up.
        let bar = app.navigationBars.element(boundBy: 1).coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        bar.press(forDuration: 0.1, thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.1)))
        XCTAssert(app.staticTexts["Microphone"].waitForExistence(timeout: 5))
        sleep(1)
        picture("24-setup")
        let microphone = app.staticTexts["Microphone"].frame
        // The page under the sheet lists the models too.
        let models = app.staticTexts.matching(identifier: "Indic Transcribe Flex")
        models.element(boundBy: models.count - 1).tap()
        XCTAssert(app.switches["Hindi"].waitForExistence(timeout: 5), "a model's languages are on its own page")
        sleep(1)
        picture("25-model-languages")
        XCTAssertLessThan(
            element("Script").frame.minY, app.switches["Hindi"].frame.minY, "the script stands over the languages")
        app.navigationBars["Indic Transcribe Flex"].buttons.firstMatch.tap()
        XCTAssert(app.staticTexts["Microphone"].waitForExistence(timeout: 5))
        sleep(1)
        XCTAssertEqual(app.staticTexts["Microphone"].frame, microphone, "setup moved")
    }

    /// U21: the Macs are one tap away on Chats too, a switch there stays there, and one Mac needs no button.
    func testSwitchingAMacFromHome() {
        let macs = app.buttons["Your Macs"]
        XCTAssert(macs.waitForExistence(timeout: 5))
        XCTAssertEqual(macs.value as? String, "Studio Mac")
        for name in ["Activity", "Your Macs", "Search", "Settings"] {
            XCTAssert(app.buttons[name].firstMatch.isHittable, "\(name) has its place beside the title")
        }
        picture("51-home-macs")
        macs.tap()
        app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'MacBook Air'")).firstMatch.tap()
        XCTAssert(app.buttons["Settings"].waitForExistence(timeout: 5), "it stays on Chats")
        XCTAssertEqual(macs.value as? String, "MacBook Air")
        picture("52-home-switched")
        app.buttons["Settings"].tap()
        let remove = app.buttons["Remove “MacBook Air”"]
        XCTAssert(macs.waitForExistence(timeout: 5))
        for _ in 0..<4 where !remove.isHittable { app.swipeUp() }
        remove.tap()
        app.alerts.buttons["Remove"].tap()
        XCTAssert(app.buttons["Settings"].waitForExistence(timeout: 5))
        XCTAssertFalse(macs.exists)
    }

    /// U10b: the header of Settings switches Macs; removing one asks first, then opens the other.
    func testSwitchingAndRemovingAMac() {
        app.buttons["Settings"].tap()
        let macs = app.buttons["Your Macs"]
        XCTAssert(macs.waitForExistence(timeout: 5))
        XCTAssertEqual(macs.value as? String, "Studio Mac")
        macs.tap()
        XCTAssert(app.buttons["Pair Another Mac…"].waitForExistence(timeout: 5))
        picture("46-macs")
        app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'MacBook Air'")).firstMatch.tap()
        let remove = app.buttons["Remove “MacBook Air”"]
        XCTAssert(macs.waitForExistence(timeout: 5), "it stays in Settings")
        XCTAssertEqual(macs.value as? String, "MacBook Air")
        for _ in 0..<4 where !remove.isHittable { app.swipeUp() }
        remove.tap()
        XCTAssert(app.alerts.firstMatch.waitForExistence(timeout: 5))
        picture("47-remove")
        app.alerts.buttons["Remove"].tap()
        XCTAssert(app.buttons["Settings"].waitForExistence(timeout: 5))
        app.buttons["Settings"].tap()
        XCTAssertEqual(macs.value as? String, "Studio Mac")
        macs.tap()
        app.buttons["Pair Another Mac…"].tap()
        XCTAssert(app.staticTexts["Pair with QR Code"].waitForExistence(timeout: 5))
        picture("48-pair-another")
    }

    /// U11: what waits for the Mac is one tap away, and the mic listens until it is told to stop.
    func testDictatingAndItsActivity() {
        app.buttons["Activity"].firstMatch.tap()
        XCTAssert(app.staticTexts["1 dictation waiting"].waitForExistence(timeout: 5))
        sleep(1)
        picture("22-activity")
        app.buttons["Close"].firstMatch.tap()
        app.buttons["Dictate"].firstMatch.tap()
        let cancel = app.buttons["Cancel"].firstMatch
        XCTAssert(cancel.waitForExistence(timeout: 5))
        picture("23-dictating")
        cancel.tap()
        XCTAssert(cancel.waitForNonExistence(timeout: 5))
    }

    /// U12: with the Mac out of reach one line says so, and what needs the Mac says why it can't.
    func testTheMacIsOutOfReach() {
        openAway()
        XCTAssert(app.buttons["Try Again"].waitForExistence(timeout: 10))
        sleep(1)
        picture("25-away-line")
        app.staticTexts["Launch checklist"].press(forDuration: 1.2)
        app.buttons["Rename…"].firstMatch.tap()
        XCTAssert(app.alerts.firstMatch.waitForExistence(timeout: 5))
        XCTAssertFalse(app.alerts.textFields.firstMatch.exists, "nothing is asked that can't be done")
        picture("26-away-rename")
    }

    /// U13: the code is scanned in a sheet over the welcome page, which stays in sight.
    func testPairingScansInASheet() {
        app.terminate()
        app.launchArguments = []
        app.launch()
        XCTAssert(app.buttons["Get Started"].waitForExistence(timeout: 10))
        XCTAssert(app.staticTexts["Roci in your pocket"].exists)
        picture("27-welcome")
        app.buttons["Get Started"].tap()
        let bar = app.navigationBars["Pair with QR Code"]
        XCTAssert(bar.waitForExistence(timeout: 5))
        sleep(1)
        XCTAssertFalse(app.staticTexts["Pairing…"].exists, "it reads a code before it pairs")
        XCTAssertGreaterThan(bar.frame.minY, app.frame.height / 5, "the page behind stays in sight")
        picture("28-scan")
    }

    /// U13b: without a Mac, the welcome page opens a sample to look round in, and the way out of it.
    func testTheSampleOpensAndIsLeft() {
        app.terminate()
        app.launchArguments = []
        app.launch()
        XCTAssert(app.buttons["Try a Sample"].waitForExistence(timeout: 10))
        XCTAssert(app.buttons["Dictate on This iPhone"].exists)
        app.buttons["Try a Sample"].tap()
        XCTAssert(app.staticTexts["Launch checklist"].waitForExistence(timeout: 5))
        picture("44-sample")
        app.buttons["Leave"].firstMatch.tap()
        XCTAssert(app.buttons["Get Started"].waitForExistence(timeout: 5))
    }

    /// U13c: the AI companies are asked about once; until then, sending brings the question back.
    func testTheCompaniesAreAskedAboutOnce() {
        app.terminate()
        app.launchArguments = ["--mock", "--mock-consent"]
        app.launch()
        XCTAssert(app.buttons["Not Now"].waitForExistence(timeout: 10))
        picture("45-companies")
        app.buttons["Not Now"].tap()
        XCTAssert(app.buttons["Not Now"].waitForNonExistence(timeout: 5))
        openSavedChat()
        app.textViews.firstMatch.tap()
        app.textViews.firstMatch.typeText("What is still open?")
        app.buttons["Send"].firstMatch.tap()
        XCTAssert(app.buttons["Continue"].waitForExistence(timeout: 5), "nothing is sent before the answer")
        app.buttons["Continue"].tap()
        XCTAssert(app.buttons["Continue"].waitForNonExistence(timeout: 5))
        app.buttons["Send"].firstMatch.tap()
        XCTAssert(app.buttons["Stop"].firstMatch.waitForExistence(timeout: 5), "the question kept its words and goes")
    }

    /// U14: scrolled, a list runs on under the floating buttons at both edges (seen best at a large text size).
    func testListsRunUnderTheirButtons() {
        app.swipeUp(velocity: .slow)
        picture("29-chats-scrolled")
        app.buttons["Settings"].firstMatch.tap()
        XCTAssert(app.staticTexts["Studio Mac"].waitForExistence(timeout: 5))
        app.swipeUp(velocity: .slow)
        picture("30-settings-scrolled")
        app.navigationBars.buttons.element(boundBy: 0).tap()
        app.swipeDown()
        app.staticTexts["Dictations"].firstMatch.tap()
        XCTAssert(app.navigationBars["Dictations"].waitForExistence(timeout: 5))
        app.swipeUp(velocity: .slow)
        picture("31-dictations-scrolled")
    }

    /// U15: both searches find words, and both say the same while the Mac, which does the searching, is away.
    func testSearchFindsOrSaysItNeedsTheMac() {
        openDictations()
        search("parcel")
        XCTAssert(app.staticTexts["Pick up the parcel before six."].waitForExistence(timeout: 5))
        picture("32-dictations-found")
        let needsMac = app.staticTexts["Search needs your Mac"]
        openAway()
        openDictations()
        search("parcel")
        XCTAssert(needsMac.waitForExistence(timeout: 5))
        picture("33-dictations-search-away")
        openAway()
        app.buttons["Search"].firstMatch.tap()
        search("Launch")
        XCTAssert(needsMac.waitForExistence(timeout: 5))
        picture("34-chat-search-away")
    }

    /// U16: an empty box offers the wave, a typed one Send; talking fills the page, goes on in the row, and ends.
    func testTalkingInAChat() {
        openSavedChat()
        let talk = app.buttons["chat.converse"].firstMatch
        XCTAssert(talk.waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["chat.send"].firstMatch.exists, "one round button")
        picture("35-wave")
        talk.tap()
        let showChat = app.buttons["Show the chat"].firstMatch
        XCTAssert(showChat.waitForExistence(timeout: 5))
        sleep(3)
        picture("36-talking")
        showChat.tap()
        let end = app.buttons["End the voice conversation"].firstMatch
        XCTAssert(end.waitForExistence(timeout: 5))
        sleep(1)
        picture("37-talking-in-chat")
        end.tap()
        XCTAssert(talk.waitForExistence(timeout: 10), "the box is back")
        sleep(1)
        XCTAssertFalse(app.keyboards.firstMatch.exists, "the keyboard came up over the chat")
        picture("38-after-talking")
    }

    /// U17: the mic dictates into the box, and its words can then be sent.
    func testDictatingInAChat() {
        openSavedChat()
        app.buttons["chat.voice"].firstMatch.tap()
        let stop = app.buttons["Stop and put the words in the box"].firstMatch
        XCTAssert(stop.waitForExistence(timeout: 5))
        sleep(2)
        picture("39-dictating-in-chat")
        stop.tap()
        XCTAssert(app.buttons["chat.send"].firstMatch.waitForExistence(timeout: 10), "words can be sent")
        sleep(1)
        picture("40-dictated")
    }

    /// U18: the Mac's vocabulary is read and changed from the iPhone.
    func testTheVocabularyIsTheMacs() {
        app.buttons["Settings"].tap()
        app.staticTexts["Dictation"].tap()
        XCTAssert(app.staticTexts["Your Mac writes it"].waitForExistence(timeout: 5))
        let row = app.staticTexts["Custom Vocabulary"].firstMatch
        if !row.isHittable { app.swipeUp() }
        row.tap()
        XCTAssert(app.navigationBars["Custom Vocabulary"].waitForExistence(timeout: 5))
        app.navigationBars.buttons["Add Term"].tap()
        let field = app.textFields["term-field"]
        XCTAssert(field.waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["Add"].firstMatch.isEnabled, "an empty term can't be added")
        sleep(1)
        picture("41-add-term")
        field.typeText("Kubernetes")
        picture("41-term")
        app.buttons["Add"].firstMatch.tap()
        XCTAssert(app.staticTexts["Kubernetes"].waitForExistence(timeout: 5))
        sleep(1)
        picture("42-vocabulary")
        app.staticTexts["Kubernetes"].tap()
        XCTAssert(app.buttons["Delete Term"].waitForExistence(timeout: 5))
        picture("43-edit-term")
    }

    /// U19: the app's own keyboard types by itself, and says what dictating needs only when it is asked to.
    /// For a simulator where it is added and chosen, without Full Access; skipped where it isn't.
    func testTheKeyboardTypes() throws {
        openSavedChat()
        let composer = app.textViews["chat.composer"].firstMatch
        composer.tap()
        try XCTSkipUnless(app.keys["Numbers"].waitForExistence(timeout: 8), "the app's keyboard isn't the one shown")
        picture("49-keyboard")
        for name in ["H", "i"] { app.keys[name].tap() }
        app.keys["space"].doubleTap()
        for name in ["Y", "e", "s", "x"] { app.keys[name].tap() }
        app.keys["Delete"].tap()
        for name in ["Numbers", "1"] { app.keys[name].tap() }
        XCTAssertEqual(composer.value as? String, "Hi. Yes1")
        picture("50-keyboard-numbers")
        let space = app.keys["space"].frame
        // Not iOS's own microphone under it, which has the same name.
        let ship = app.buttons.matching(NSPredicate(format: "label == 'Dictate' AND identifier != 'dictation'"))
        ship.firstMatch.tap()
        sleep(1)
        picture("51-keyboard-asked")
        XCTAssertEqual(ship.firstMatch.value as? String, "To dictate, allow Full Access in Settings")
        XCTAssertEqual(app.keys["space"].frame, space, "the keys stay where they are")
    }

    /// U22: a long message grows the composer to its limit, then scrolls inside it.
    func testALongMessageScrollsInItsBox() {
        openSavedChat()
        let composer = app.textViews["chat.composer"].firstMatch
        composer.tap()
        composer.typeText(String(repeating: "Ask Priya about the beta invite. ", count: 9))
        sleep(1)
        let full = composer.frame.height
        picture("58-composer-full")
        composer.typeText(String(repeating: "And then the launch. ", count: 5))
        sleep(1)
        XCTAssertEqual(composer.frame.height, full, accuracy: 1, "it stops growing")
    }

    /// Whatever says `words`: a row reads its title and detail as one.
    private func element(_ words: String) -> XCUIElement {
        app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS %@", words)).firstMatch
    }

    private func openAway() {
        app.terminate()
        app.launchArguments = ["--mock", "--mock-away"]
        app.launch()
    }

    private func openDictations() {
        app.staticTexts["Dictations"].firstMatch.tap()
        XCTAssert(app.navigationBars["Dictations"].waitForExistence(timeout: 5))
    }

    private func search(_ words: String) {
        let field = app.searchFields.firstMatch
        XCTAssert(field.waitForExistence(timeout: 5))
        field.tap()
        field.typeText(words)
    }

    /// Home's field opens a new chat; it is named after the app.
    private func ask() {
        app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Ask '")).firstMatch.tap()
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
