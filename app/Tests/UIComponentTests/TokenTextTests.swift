import AppKit
import Testing

@testable import UI

/// Text with tokens in it, and the system text view that holds it.
@MainActor struct TokenTextTests {
    private let atlas = TextToken(id: "p1", title: "Atlas", systemImage: "folder")

    private func field(_ text: TokenText) -> TokenTextView {
        let view = TokenTextView.make()
        view.take(text)
        return view
    }

    // T1: a token's place is off after an accent, so a sent message marks the wrong words.
    @Test func placesAreInThePlainText() {
        let text = TokenText([.text("Prep é "), .token(atlas), .text(" now")])
        #expect(text.plain == "Prep é Atlas now")
        #expect(text.tokens.map(\.range) == [8..<13])
    }

    // T2: an email address, a path or a stray "@" opens the picker, or a real one doesn't.
    @Test(arguments: [
        ("@atl", "@atl"), ("for @atl", "@atl"), ("(@atl", "@atl"), ("@weekly st", "@weekly st"), ("/rev", "/rev"),
        ("👩🏽‍🚀 @atl", "@atl"), ("/rev @atl", "@atl"), ("sam@site.com", nil), ("@ x", nil), ("a/b", nil),
        ("see /skills", nil), ("@at\nx", nil),
    ])
    func aWordOpensOnlyWhereOneStarts(text: String, typed: String?) {
        let word = TypedWord.find(in: text, caret: (text as NSString).length)
        #expect(word.map { (text as NSString).substring(with: $0.range) } == typed)
        #expect(word.map { String($0.trigger) + $0.query } == typed)
    }

    // T2: what follows the caret is searched for too.
    @Test func aWordEndsAtTheCaret() {
        #expect(TypedWord.find(in: "ask @atlas today", caret: 8)?.query == "atl")
    }

    // T3: a word runs on across a token already picked.
    @Test func aTokenEndsAWord() {
        let text = "@a\(TypedWord.tokenCharacter) b"
        #expect(TypedWord.find(in: text, caret: (text as NSString).length) == nil)
    }

    // T4: a pick mid-sentence eats the words around it, or can't be undone.
    @Test func pickingKeepsTheTextOnBothSides() {
        let view = field(TokenText("ask @atl today"))
        let window = NSWindow()
        window.contentView = view
        view.insert(atlas, replacing: NSRange(location: 4, length: 4))
        #expect(view.value == TokenText([.text("ask "), .token(atlas), .text(" today")]))
        #expect(view.selectedRange() == NSRange(location: 6, length: 0))
        view.undoManager?.undo()
        #expect(view.value == TokenText("ask @atl today"))
    }

    // T4: words typed after a pick join the token.
    @Test func wordsAfterATokenAreWords() {
        let view = field(TokenText("@atl"))
        view.insert(atlas, replacing: NSRange(location: 0, length: 4))
        view.insertText("now", replacementRange: view.selectedRange())
        #expect(view.value == TokenText([.token(atlas), .text(" now")]))
    }

    // T5: Backspace leaves part of a token behind.
    @Test func backspaceTakesATokenWhole() {
        let view = field(TokenText([.text("for "), .token(atlas)]))
        view.deleteBackward(nil)
        #expect(view.value == TokenText("for "))
    }

    // T6: a copied token is lost here, or pastes elsewhere as an empty box.
    @Test func aCopiedTokenStaysOneHereAndIsItsNameElsewhere() {
        let board = NSPasteboard.withUniqueName()
        defer { board.releaseGlobally() }
        let copied = TokenText([.text("for "), .token(atlas)])
        let view = field(copied)
        view.selectAll(nil)
        #expect(view.writeSelection(to: board, types: view.writablePasteboardTypes))
        #expect(board.string(forType: .string) == "for Atlas")
        let other = field(TokenText())
        #expect(other.readSelection(from: board, type: TokenTextView.tokensType))
        #expect(other.value == copied)
    }

    // T7: Return meant for an input method sends the message.
    @Test func keysWaitWhileComposing() {
        let view = field(TokenText())
        var keys: [TokenFieldKey] = []
        view.onKey = {
            keys.append($0)
            return true
        }
        view.setMarkedText(
            "に", selectedRange: NSRange(location: 1, length: 0), replacementRange: NSRange(location: 0, length: 0))
        view.doCommand(by: #selector(NSResponder.insertNewline(_:)))
        #expect(keys.isEmpty)
        view.unmarkText()
        view.doCommand(by: #selector(NSResponder.insertNewline(_:)))
        #expect(keys == [.accept])
    }
}
