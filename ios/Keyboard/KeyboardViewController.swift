import SwiftUI
import UI
import UIKit

/// The keyboard's window onto iOS: its keys act on the text being written.
final class KeyboardViewController: UIInputViewController {
    private var model: KeyboardModel?

    override func viewDidLoad() {
        super.viewDidLoad()
        let model = KeyboardModel(
            write: { [weak self] in self?.write($0) },
            insert: { [weak self] in self?.insert($0) },
            deleteBackward: { [weak self] in self?.deleteBackward() },
            openApp: { [weak self] url in self.map { AppOpener.open(url, from: $0) } ?? false })
        self.model = model
        let host = UIHostingController(rootView: KeyboardView(model: model, switcher: self))
        host.view.backgroundColor = .clear
        host.view.translatesAutoresizingMaskIntoConstraints = false
        addChild(host)
        view.addSubview(host.view)
        NSLayoutConstraint.activate([
            host.view.topAnchor.constraint(equalTo: view.topAnchor),
            host.view.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            host.view.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            host.view.trailingAnchor.constraint(equalTo: view.trailingAnchor),
        ])
        host.didMove(toParent: self)
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        model?.appear(hasFullAccess: hasFullAccess, needsSwitchKey: needsInputModeSwitchKey)
        followText()
    }

    override func textDidChange(_ textInput: (any UITextInput)?) {
        super.textDidChange(textInput)
        followText()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        guard model?.listensItself == true else { return }
        KeyboardMicrophone.shared.attach(to: view, loads: KeyboardDictation.hasRoom)
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        model?.disappear()
        KeyboardMicrophone.shared.detach(from: view)
    }

    /// Types `text`, a space before dictated words that would touch the ones already there.
    private func write(_ text: String) {
        let last = textDocumentProxy.documentContextBeforeInput?.last
        let touches = last.map { !$0.isWhitespace } ?? false
        let isWord = text.first.map { $0.isLetter || $0.isNumber } ?? false
        insert(touches && isWord ? " " + text : text)
    }

    private func insert(_ text: String) {
        textDocumentProxy.insertText(text)
        followText()
    }

    private func deleteBackward() {
        textDocumentProxy.deleteBackward()
        followText()
    }

    private func followText() {
        let capitals: KeyTyping.Capitals =
            switch textDocumentProxy.autocapitalizationType ?? .sentences {
            case .none: .never
            case .words: .words
            case .allCharacters: .always
            default: .sentences
            }
        model?.follow(textDocumentProxy.documentContextBeforeInput ?? "", capitals: capitals)
    }
}

private struct KeyboardView: View {
    let model: KeyboardModel
    /// Weak: it holds this view.
    private(set) weak var switcher: UIInputViewController?

    var body: some View {
        DictationKeyboard(
            stage: model.stage, label: model.label, typing: model.typing, note: model.problem, heard: model.heard,
            levels: model.levels, words: Self.words, switcher: model.needsSwitchKey ? switcher : nil,
            onKey: model.press
        )
        // A keyboard has only so much of the screen, so its text stops growing, as iOS's own does.
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
    }

    private static let words = DictationKeyboard.Words(
        dictate: String(localized: "Dictate"), cancel: String(localized: "Cancel"), done: String(localized: "Done"),
        space: String(localized: "space"), delete: String(localized: "Delete"), newLine: String(localized: "return"))
}
