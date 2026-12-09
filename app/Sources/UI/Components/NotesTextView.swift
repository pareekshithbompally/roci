import AppKit
import SwiftUI

/// The system text view for notes: RTF (or plain text) in, line starts as typed, plain text and RTF out once it pauses.
struct NotesTextView: NSViewRepresentable {
    let text: String
    let formatting: Data?
    let onReady: (NSTextView) -> Void
    let onEmpty: (Bool) -> Void
    let onChange: (String, Data?) -> Void

    func makeCoordinator() -> Coordinator { Coordinator(onEmpty: onEmpty, onChange: onChange) }

    func makeNSView(context: Context) -> NSScrollView {
        let scroll = NSTextView.scrollableTextView()
        scroll.drawsBackground = false
        guard let view = scroll.documentView as? NSTextView else { return scroll }
        view.isRichText = true
        view.allowsUndo = true
        view.usesFontPanel = true
        view.importsGraphics = false
        view.drawsBackground = false
        view.textContainerInset = .zero
        view.typingAttributes = NSTextView.noteAttributes
        view.textStorage?.setAttributedString(Self.read(text, formatting: formatting))
        view.delegate = context.coordinator
        onReady(view)
        return scroll
    }

    func updateNSView(_ scroll: NSScrollView, context: Context) {
        context.coordinator.onEmpty = onEmpty
        context.coordinator.onChange = onChange
    }

    /// Leaving the notes saves what was typed since the last pause at once.
    static func dismantleNSView(_ scroll: NSScrollView, coordinator: Coordinator) {
        coordinator.saveNow()
    }

    /// The saved notes: their RTF when there is one (plain text in the notes' colour), else the plain text.
    static func read(_ text: String, formatting: Data?) -> NSAttributedString {
        guard let formatting, let styled = NSAttributedString(rtf: formatting, documentAttributes: nil) else {
            return NSAttributedString(string: text, attributes: NSTextView.noteAttributes)
        }
        let notes = NSMutableAttributedString(attributedString: styled)
        let whole = NSRange(location: 0, length: notes.length)
        notes.enumerateAttribute(.foregroundColor, in: whole) { color, run, _ in
            if color == nil { notes.addAttribute(.foregroundColor, value: Palette.appKitText, range: run) }
        }
        return notes
    }

    /// The notes as saved: RTF without the notes' own colour, so plain text follows the appearance when read back.
    static func write(_ notes: NSAttributedString) -> Data? {
        let plain = NSMutableAttributedString(attributedString: notes)
        let whole = NSRange(location: 0, length: plain.length)
        plain.enumerateAttribute(.foregroundColor, in: whole) { color, run, _ in
            if (color as? NSColor) === Palette.appKitText { plain.removeAttribute(.foregroundColor, range: run) }
        }
        return plain.rtf(from: whole)
    }

    /// Follows the view's edits: line starts as typed, the hand-back once writing pauses (or at once on leaving).
    @MainActor final class Coordinator: NSObject, NSTextViewDelegate {
        var onEmpty: (Bool) -> Void
        var onChange: (String, Data?) -> Void
        private var pending: Task<Void, Never>?
        private weak var edited: NSTextView?

        init(onEmpty: @escaping (Bool) -> Void, onChange: @escaping (String, Data?) -> Void) {
            self.onEmpty = onEmpty
            self.onChange = onChange
        }

        func textView(_ view: NSTextView, shouldChangeTextIn range: NSRange, replacementString text: String?) -> Bool {
            !view.applyNoteTyping(text, at: range)
        }

        func textDidChange(_ notification: Notification) {
            guard let view = notification.object as? NSTextView else { return }
            edited = view
            onEmpty(view.string.isEmpty)
            pending?.cancel()
            pending = Task { @MainActor [weak self] in
                try? await Task.sleep(for: Motion.saveDebounce)
                guard !Task.isCancelled else { return }
                self?.saveNow()
            }
        }

        /// Hands back the unsaved edit, if any, now.
        func saveNow() {
            pending?.cancel()
            pending = nil
            guard let view = edited else { return }
            edited = nil
            onChange(view.string, NotesTextView.write(view.attributedString()))
        }
    }
}
