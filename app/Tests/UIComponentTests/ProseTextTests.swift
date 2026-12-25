import AppKit
import SwiftUI
import Testing

@testable import UI

@MainActor
struct ProseTextTests {
    /// The menu's item takes the words selected, and waits while its popover holds others; restyling keeps the selection.
    @Test func theActionTakesTheSelectedWords() throws {
        let view = ProseTextView.make()
        view.frame = CGRect(x: 0, y: 0, width: 400, height: 40)
        func show(_ color: Color) {
            let words = ProseWords.plain(
                "We met Priya Shah today.", style: Typography.prose, color: color, matches: [], heard: nil)
            view.show(words, heard: nil)
        }
        show(Palette.primaryText)
        var picked: String?
        view.offer(TextAction(title: "Correct Name…", isEnabled: true) { _, _ in AnyView(EmptyView()) }) {
            picked = $0.words
        }
        view.setSelectedRange(NSRange(location: 7, length: 10))
        show(Palette.secondaryText)
        let menu = try #require(view.textView(view, menu: NSMenu(), for: NSEvent(), at: 7))
        let item = try #require(menu.items.first)
        #expect(item.title == "Correct Name…" && view.validateUserInterfaceItem(item))
        _ = view.perform(item.action)
        #expect(picked == "Priya Shah")
        view.keepsSelection = true
        #expect(!view.validateUserInterfaceItem(item))
    }

    /// A link shows the hand only on the system text view: a still line with one is drawn there, and no other line is.
    @Test func onlyALineWithALinkIsOnTheSystemTextView() {
        func isOnTextView(_ text: InlineMarkdown, isStill: Bool = true) -> Bool {
            let line = ProseLine(text: text, style: Typography.prose, isStill: isStill) { Text(text.shown) }
            let host = NSHostingView(rootView: line.frame(width: 400))
            host.layoutSubtreeIfNeeded()
            func holds(_ view: NSView) -> Bool { view is ProseTextView || view.subviews.contains(where: holds) }
            return holds(host)
        }
        #expect(isOnTextView("Twelve minutes. [p. 12](passage:3fa1c2)"))
        #expect(!isOnTextView("Twelve minutes. [p. 12](passage:3fa1c2)", isStill: false))
        #expect(!isOnTextView("Twelve minutes."))
    }
}
