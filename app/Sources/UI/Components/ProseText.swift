import AppKit
import SwiftUI

/// Text on the system's text view, laid out as SwiftUI's is, for a `textAction`: only that view selects the word
/// right-clicked and lets its menu be added to.
struct ProseText: View {
    let words: NSAttributedString
    /// The stretch being heard, on `HeardWash`'s wash.
    var heard: NSRange?
    let action: TextAction
    /// The words last picked and where they are; kept while the popover closes.
    @State private var picked = ProseTextView.Pick(words: "", rect: .zero)
    @State private var isOpen = false

    var body: some View {
        ProseTextHost(words: words, heard: heard, action: action, isOpen: isOpen) {
            picked = $0
            isOpen = true
        }
        .alignmentGuide(.firstTextBaseline) { _ in ascent }
        .anchoredPopover(isPresented: $isOpen, anchor: .rect(.rect(picked.rect)), arrowEdge: .bottom) {
            action.panel(picked.words) { isOpen = false }
        }
    }

    private var ascent: CGFloat {
        guard words.length > 0 else { return 0 }
        return (words.attribute(.font, at: 0, effectiveRange: nil) as? NSFont)?.ascender ?? 0
    }
}

private struct ProseTextHost: NSViewRepresentable {
    let words: NSAttributedString
    let heard: NSRange?
    let action: TextAction
    let isOpen: Bool
    let onPick: (ProseTextView.Pick) -> Void

    func makeNSView(context: Context) -> ProseTextView { ProseTextView.make() }

    func updateNSView(_ view: ProseTextView, context: Context) {
        view.show(words, heard: heard)
        view.offer(action, onPick: onPick)
        view.openLink = { context.environment.openURL($0) }
        view.keepsSelection = isOpen
    }

    func sizeThatFits(_ proposal: ProposedViewSize, nsView: ProseTextView, context: Context) -> CGSize? {
        nsView.size(fitting: proposal.width ?? .infinity)
    }
}

/// The read-only text view under `ProseText`: no scroll view, no insets, as tall as its words.
final class ProseTextView: NSTextView, NSTextViewDelegate {
    /// Words chosen for the action, and where the first line of them is.
    struct Pick: Equatable {
        var words: String
        var rect: CGRect
    }

    var openLink: (URL) -> Void = { _ in }
    /// Its popover is open: the words it is about stay selected.
    var keepsSelection = false
    private var heard: NSRange?
    private var action: TextAction?
    private var onPick: (Pick) -> Void = { _ in }

    static func make() -> ProseTextView {
        let view = ProseTextView(usingTextLayoutManager: true)
        view.isEditable = false
        view.drawsBackground = false
        view.textContainerInset = .zero
        view.textContainer?.lineFragmentPadding = 0
        view.isVerticallyResizable = false
        view.linkTextAttributes = [.foregroundColor: Palette.appKitLink, .cursor: NSCursor.pointingHand]
        view.delegate = view
        return view
    }

    func show(_ words: NSAttributedString, heard: NSRange?) {
        if textStorage?.isEqual(to: words) == false {
            // The same words restyled, as playback moves on, keep what is selected.
            let selected = string == words.string ? selectedRange() : NSRange(location: 0, length: 0)
            textStorage?.setAttributedString(words)
            setSelectedRange(selected)
        }
        guard heard != self.heard else { return }
        self.heard = heard
        needsDisplay = true
    }

    func offer(_ action: TextAction, onPick: @escaping (Pick) -> Void) {
        self.action = action
        self.onPick = onPick
    }

    /// The size of the words in `width`, or on their own lines when it is unbounded.
    func size(fitting width: CGFloat) -> CGSize {
        guard width > 0, let words = textStorage else { return .zero }
        let room = CGSize(width: width.isFinite ? width : .greatestFiniteMagnitude, height: .greatestFiniteMagnitude)
        let used = words.boundingRect(with: room, options: [.usesLineFragmentOrigin, .usesFontLeading])
        return CGSize(width: width.isFinite ? width : used.width.rounded(.up), height: used.height.rounded(.up))
    }

    // MARK: The menu

    func textView(_ view: NSTextView, menu: NSMenu, for event: NSEvent, at charIndex: Int) -> NSMenu? {
        guard let action, selectedRange().length > 0 else { return menu }
        let item = NSMenuItem(title: action.title, action: #selector(pickSelection), keyEquivalent: "")
        item.target = self
        menu.insertItem(item, at: 0)
        menu.insertItem(.separator(), at: 1)
        return menu
    }

    /// Off while its popover is open: that one is about other words, and may hold what the person typed.
    override func validateUserInterfaceItem(_ item: any NSValidatedUserInterfaceItem) -> Bool {
        guard item.action == #selector(pickSelection) else { return super.validateUserInterfaceItem(item) }
        return action?.isEnabled == true && !keepsSelection
    }

    @objc private func pickSelection() {
        let range = selectedRange()
        guard let first = lines(of: range).first else { return }
        onPick(Pick(words: (string as NSString).substring(with: range), rect: first))
    }

    func textView(_ view: NSTextView, clickedOnLink link: Any, at charIndex: Int) -> Bool {
        guard let url = link as? URL else { return false }
        openLink(url)
        return true
    }

    /// One text has a selection at a time: a click elsewhere lets this one's go, as SwiftUI's text does.
    override func resignFirstResponder() -> Bool {
        let resigns = super.resignFirstResponder()
        if resigns, !keepsSelection { setSelectedRange(NSRange(location: 0, length: 0)) }
        return resigns
    }

    // MARK: Words being heard

    override func drawBackground(in rect: NSRect) {
        super.drawBackground(in: rect)
        guard let heard else { return }
        Palette.appKit(Palette.heardFill).setFill()
        for line in lines(of: heard) {
            let wash = line.insetBy(dx: -Spacing.hairline, dy: .zero)
            NSBezierPath(roundedRect: wash, xRadius: Radius.small, yRadius: Radius.small).fill()
        }
    }

    /// Where `range` is, a rect for each line.
    private func lines(of range: NSRange) -> [CGRect] {
        guard let manager = textLayoutManager, let content = manager.textContentManager,
            let start = content.location(content.documentRange.location, offsetBy: range.location),
            let end = content.location(start, offsetBy: range.length),
            let words = NSTextRange(location: start, end: end)
        else { return [] }
        var lines: [CGRect] = []
        manager.enumerateTextSegments(in: words, type: .standard) { _, rect, _, _ in
            // A line's pieces, cut where their style changes, are one.
            if let last = lines.last, abs(last.minY - rect.minY) < 1 {
                lines[lines.count - 1] = last.union(rect)
            } else {
                lines.append(rect)
            }
            return true
        }
        return lines
    }
}
