import Foundation
import Observation
import Typing
import UI
import UIKit

/// Writes in the text the keyboard is up for: what its keys type, words put right, swiped and offered.
@Observable @MainActor
final class KeyboardWriter {
    /// What the keys show: told only when it changes.
    private(set) var face = KeyTyping.Face()
    /// Nil in an empty text, and where the text is no prose.
    private(set) var suggestions: [WordTyping.Suggestion]?
    @ObservationIgnored private var typing = KeyTyping() {
        didSet { if face != typing.face { face = typing.face } }
    }
    /// The process's: iOS makes a keyboard anew for each text, and the words the user kept stay kept.
    private static var words = WordTyping()
    private let findText: () -> (any UITextDocumentProxy)?
    private let checker = UITextChecker()
    /// Names from Contacts and the user's own shortcuts.
    @ObservationIgnored private var names: Set<String> = []
    @ObservationIgnored private var suggesting: Task<Void, Never>?
    private static let language = "en_US"
    /// Texts whose words are not prose.
    private static let plainKinds: Set<UIKeyboardType> = [.URL, .emailAddress, .webSearch, .asciiCapableNumberPad]

    init(findText: @escaping () -> (any UITextDocumentProxy)?) {
        self.findText = findText
    }

    @ObservationIgnored private var written = WrittenText()
    /// Reads the text again once an app that was behind has had its time.
    @ObservationIgnored private var checking: Task<Void, Never>?

    /// The text before the cursor.
    var before: String { written.read(report, at: .now) }

    private var report: WrittenText.Report {
        guard let text = findText() else { return .init() }
        return .init(
            before: text.documentContextBeforeInput ?? "", after: text.documentContextAfterInput ?? "",
            hasText: text.hasText)
    }

    /// The keyboard comes up for a text.
    func begin() {
        written = WrittenText()
        follow()
    }

    func learn(_ lexicon: UILexicon) { names = Set(lexicon.entries.map(\.documentText)) }

    /// Loads the iPhone's dictionary, which takes a moment, before the first word needs it.
    func prepare() { _ = isKnown("the") }

    func press(_ key: KeyboardKey) {
        switch key {
        case .shift: typing.pressShift(at: .now)
        case .page(let page): typing.show(page)
        case .type(let character, let place): type(character, at: place)
        case .space: space()
        case .newLine: end(with: "\n")
        case .delete: change(else: TextEdit(deleting: 1)) { $0.delete(after: $1) }
        case .swipe(let path): swipe(path)
        case .pick(let place): pick(place)
        case .dictate, .cancel, .done: break
        }
    }

    func apply(_ edit: TextEdit?) {
        guard let edit, let text = findText() else { return }
        written.write(edit, over: before, at: .now)
        for _ in 0..<edit.deleting { text.deleteBackward() }
        if !edit.typing.isEmpty { text.insertText(edit.typing) }
        follow()
    }

    /// The text or the cursor changed.
    func follow() {
        let before = before
        typing.follow(before, capitals: capitals)
        suggest(after: before)
        checking?.cancel()
        guard before != report.before else { return }
        checking = Task { [weak self] in
            try? await Task.sleep(for: WrittenText.patience)
            guard !Task.isCancelled, let self, self.before != before else { return }
            follow()
        }
    }

    // MARK: Keys

    private func type(_ key: String, at place: KeyPlace) {
        let text = typing.type(key)
        guard let character = text.first else { return }
        guard character.isLetter else { return end(with: character) }
        change(else: TextEdit(typing: text)) { $0.type(character, at: place, after: $1) }
    }

    private func space() {
        guard typing.pressSpace(at: .now) == .endSentence else { return end(with: " ") }
        apply(TextEdit(deleting: 1, typing: ". "))
    }

    private func end(with mark: Character) {
        let corrects = corrects
        change(else: TextEdit(typing: String(mark))) {
            $0.end(with: mark, after: $1, corrects: corrects, isKnown: isKnown)
        }
    }

    private func swipe(_ path: [KeyPlace]) {
        let (shift, startsSentences) = (face.shift, capitals != .never)
        change {
            $0.swipe(
                path, after: $1, isCapital: shift != .off, isLocked: shift == .locked, startsSentences: startsSentences,
                isKnown: isKnown)
        }
    }

    private func pick(_ place: Int) {
        guard let suggestions, suggestions.indices.contains(place) else { return }
        change { $0.pick(suggestions[place], after: $1) }
    }

    /// `plain`: what the key does without a list of words.
    private func change(else plain: TextEdit? = nil, _ act: (inout WordTyping, String) -> TextEdit?) {
        guard var words = Self.words else { return apply(plain) }
        let edit = act(&words, before)
        Self.words = words
        apply(edit)
    }

    // MARK: The text's own wishes

    private var corrects: Bool {
        guard let text = findText() else { return false }
        return text.autocorrectionType != .no && !Self.plainKinds.contains(text.keyboardType ?? .default)
    }

    private var capitals: KeyTyping.Capitals {
        switch findText()?.autocapitalizationType ?? .sentences {
        case .none: .never
        case .words: .words
        case .allCharacters: .always
        default: .sentences
        }
    }

    private func isKnown(_ word: String) -> Bool {
        if names.contains(word) { return true }
        let all = NSRange(location: 0, length: word.utf16.count)
        let wrong = checker.rangeOfMisspelledWord(
            in: word, range: all, startingAt: 0, wrap: false, language: Self.language)
        return wrong.location == NSNotFound
    }

    /// After the key has shown, and only for the newest text.
    private func suggest(after before: String) {
        suggesting?.cancel()
        suggesting = Task { [weak self] in
            await Task.yield()
            guard !Task.isCancelled, let self else { return }
            let found =
                before.isEmpty || !corrects
                ? nil : Self.words?.suggest(after: before, corrects: true, isKnown: isKnown)
            if found != suggestions { suggestions = found }
        }
    }
}
