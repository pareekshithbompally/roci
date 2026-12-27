import SwiftUI
import Typing
import UI
import UIKit

/// The keyboard's window onto iOS: its keys act on the text being written.
final class KeyboardViewController: UIInputViewController {
    private var model: KeyboardModel?

    override func loadView() { view = KeyboardInputView(frame: .zero, inputViewStyle: .keyboard) }

    override func viewDidLoad() {
        super.viewDidLoad()
        let model = KeyboardModel(
            writer: KeyboardWriter { [weak self] in self?.textDocumentProxy },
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
        model?.writer.follow()
    }

    override func textDidChange(_ textInput: (any UITextInput)?) {
        super.textDidChange(textInput)
        model?.writer.follow()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        // iOS holds touches by the screen's sides back in case they start a gesture of its own: q, a, p and delete lag.
        view.window?.gestureRecognizers?.forEach { $0.delaysTouchesBegan = false }
        Task { model?.writer.learn(await requestSupplementaryLexicon()) }
        model?.writer.prepare()
        guard model?.listensItself == true else { return }
        KeyboardMicrophone.shared.attach(to: view, loads: KeyboardDictation.hasRoom)
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        model?.disappear()
        KeyboardMicrophone.shared.detach(from: view)
    }
}

private struct KeyboardView: View {
    let model: KeyboardModel
    /// Weak: it holds this view.
    private(set) weak var switcher: UIInputViewController?

    var body: some View {
        DictationKeyboard(
            stage: model.stage, label: model.label, face: model.writer.face, suggestions: suggestions,
            note: model.problem, levels: model.levels, words: Self.words,
            switcher: model.needsSwitchKey ? switcher : nil, onKey: model.press
        )
        // A keyboard has only so much of the screen, so its text stops growing, as iOS's own does.
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
    }

    private var suggestions: [SuggestionLine.Word]? {
        model.writer.suggestions?.map { word in
            .init(word.text, isTyped: word.kind == .typed || word.kind == .undo, isChosen: word.kind == .correction)
        }
    }

    private static let words = DictationKeyboard.Words(
        dictate: String(localized: "Dictate"), cancel: String(localized: "Cancel"), done: String(localized: "Done"),
        space: String(localized: "space"), delete: String(localized: "Delete"), newLine: String(localized: "return"))
}
