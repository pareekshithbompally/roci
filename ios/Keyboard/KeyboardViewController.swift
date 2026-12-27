import SwiftUI
import Typing
import UI
import UIKit

/// The keyboard's window onto iOS: its keys act on the text being written.
final class KeyboardViewController: UIInputViewController {
    private var model: KeyboardModel?
    /// Loads what the keys don't need, one thing after the other.
    private var loading: Task<Void, Never>?
    private lazy var height = view.heightAnchor.constraint(equalToConstant: .zero)

    override func loadView() {
        super.loadView()
        let given = inputView
        let keys = KeyboardInputView(frame: view.frame, inputViewStyle: .keyboard)
        // Sized the way iOS set up the view it gave.
        keys.allowsSelfSizing = given?.allowsSelfSizing ?? true
        keys.autoresizingMask = given?.autoresizingMask ?? []
        keys.translatesAutoresizingMaskIntoConstraints = given?.translatesAutoresizingMaskIntoConstraints ?? true
        inputView = keys
        if view !== keys { view = keys }
    }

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
        // iOS holds the view to a height of its own as it brings the keyboard up.
        height.priority = .required - 1
    }

    /// As tall as its keys before it shows, so what is written in moves once.
    private func fitHeight() {
        // iOS may only know once the keyboard is up; the keys and their height go by the same answer.
        if model?.needsSwitchKey != needsInputModeSwitchKey { model?.needsSwitchKey = needsInputModeSwitchKey }
        let tall = DictationKeyboard.height(
            width: view.bounds.width, isTurned: traitCollection.verticalSizeClass == .compact,
            hasSwitchKey: needsInputModeSwitchKey)
        guard height.constant != tall || !height.isActive else { return }
        UIView.performWithoutAnimation {
            height.constant = tall
            height.isActive = true
            preferredContentSize.height = tall
        }
    }

    override func viewWillLayoutSubviews() {
        super.viewWillLayoutSubviews()
        fitHeight()
    }

    override func didReceiveMemoryWarning() {
        super.didReceiveMemoryWarning()
        loading?.cancel()
        KeyboardMicrophone.shared.release()
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        model?.appear(hasFullAccess: hasFullAccess)
        model?.writer.begin()
        fitHeight()
    }

    override func textDidChange(_ textInput: (any UITextInput)?) {
        super.textDidChange(textInput)
        model?.writer.follow()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        // iOS holds touches by the screen's sides back in case they start a gesture of its own: q, a, p and delete lag.
        view.window?.gestureRecognizers?.forEach { $0.delaysTouchesBegan = false }
        KeyboardMicrophone.shared.attach(to: view)
        loading = Task { [weak self] in
            guard let names = await self?.requestSupplementaryLexicon(), !Task.isCancelled, let model = self?.model
            else { return }
            model.writer.learn(names)
            model.writer.prepare()
            await Task.yield()
            if !Task.isCancelled { await model.prepare() }
        }
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        loading?.cancel()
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
