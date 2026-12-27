import Client
import Foundation
import Observation
import UI

/// What the keyboard shows and does: it dictates by itself with Apple's model, or asks the app to, and types the words.
@Observable @MainActor
final class KeyboardModel {
    private(set) var stage = DictationKeyboard.Stage.ready
    /// Why it can't dictate, or how the last dictation went wrong.
    private var problem: String?
    /// Until when the microphone is on: dictating starts here, without opening the app.
    private var micOpenUntil: Date?
    private(set) var canDictate = false
    private(set) var needsSwitchKey = false
    /// The words so far, where the model writes as it listens.
    private(set) var heard = (committed: "", tentative: "")
    /// The voice's newest loudness, for the line to read as it draws: never observed.
    @ObservationIgnored let levels = HorizonLevels()

    private let link = KeyboardLink(group: Bundle.main.string("AppGroup"))
    private let type: (String) -> Void
    private let deleteBackward: () -> Void
    private let openApp: (URL) -> Bool
    /// The dictation running in the keyboard itself.
    private var dictation: KeyboardDictation?
    /// It couldn't dictate by itself and said why: the next press opens the app.
    private var isRefused = false
    private var isShown = false
    /// The dictation this keyboard asked for.
    private var job: String?
    private var following: [Task<Void, Never>] = []
    /// Waits for the app to answer what was asked: iOS may have closed it.
    private var asking: Task<Void, Never>?
    private static let answerLimit = Duration.seconds(1)

    init(type: @escaping (String) -> Void, deleteBackward: @escaping () -> Void, openApp: @escaping (URL) -> Bool) {
        self.type = type
        self.deleteBackward = deleteBackward
        self.openApp = openApp
    }

    var label: String {
        switch stage {
        case .ready: String(localized: "Ready")
        case .dictating(.recording, _): String(localized: "Listening")
        case .dictating(.transcribing, _): String(localized: "Transcribing")
        case .dictating: String(localized: "Starting")
        }
    }

    /// Apple's model is chosen, so the keyboard needs its own microphone.
    var listensItself: Bool { canDictate && link?.appleLanguage != nil }

    /// The line under the app's key.
    var note: String? {
        let mic = micOpenUntil.map { $0.formatted(date: .omitted, time: .shortened) }
        return problem ?? mic.map { String(localized: "Microphone on until \($0)") }
    }

    func appear(hasFullAccess: Bool, needsSwitchKey: Bool) {
        self.needsSwitchKey = needsSwitchKey
        canDictate = hasFullAccess && link != nil
        guard canDictate, let link else {
            problem = String(localized: "To dictate, turn on Allow Full Access for this keyboard in Settings.")
            return
        }
        isShown = true
        link.noteFullAccess()
        if let language = link.appleLanguage { KeyboardDictation.prepare(language: language) }
        job = link.lastJob
        rest(nil)
        // The last dictation's words are still being written.
        if dictation != nil { stage = .dictating(.transcribing, since: .now) }
        follow()
        followHeard()
        stopFollowing()
        following = [
            Task { [weak self] in for await _ in link.statusChanges() { self?.follow() } },
            Task { [weak self] in for await _ in link.heardChanges() { self?.followHeard() } },
            Task { [weak self] in for await bands in link.levels() { self?.levels.bands = bands } },
        ]
    }

    func disappear() {
        isShown = false
        stopFollowing()
        asking?.cancel()
        // Its words wait for the next keyboard.
        dictation?.finish()
    }

    private func stopFollowing() {
        for task in following { task.cancel() }
        following = []
    }

    func press(_ key: DictationKeyboard.Key) {
        switch key {
        case .dictate: start()
        case .done: finish()
        case .cancel: cancel()
        case .space: type(" ")
        case .newLine: type("\n")
        case .delete: deleteBackward()
        }
    }

    /// The app listens while its microphone is open, for a model only it can run, or after the keyboard said that it can't.
    private func start() {
        guard let link, dictation == nil else { return }
        let ownLanguage = isRefused ? nil : link.appleLanguage
        let job = UUID().uuidString
        self.job = job
        rest(nil)
        let begin: () -> Void = { [weak self] in
            if let ownLanguage { self?.dictate(job, in: ownLanguage) } else { self?.open(job) }
        }
        guard link.status.isMicOpen else { return begin() }
        stage = .dictating(.starting, since: .now)
        // An app that iOS closed doesn't answer.
        ask(.start, onSilence: { begin() })
    }

    private func finish() {
        guard let dictation else { return ask(.finish) { [weak self] in self?.lose() } }
        if case .dictating(_, let since) = stage { stage = .dictating(.transcribing, since: since) }
        dictation.finish()
    }

    private func cancel() {
        guard let dictation else { return ask(.cancel) { [weak self] in self?.lose() } }
        dictation.cancel()
        self.dictation = nil
        stop(nil)
        follow()
    }

    // MARK: In the keyboard itself

    private func dictate(_ job: String, in language: String) {
        let dictation = KeyboardDictation(language: language)
        self.dictation = dictation
        stage = .dictating(.starting, since: .now)
        // Holds the model until the words are in: the keyboard may go before.
        Task {
            do {
                settle(try await dictation.write { show($0, bands: $1, of: dictation) }, job: job, of: dictation)
            } catch let refusal as KeyboardDictation.Refusal {
                refuse(refusal, of: dictation)
            } catch {}
        }
    }

    private func show(_ text: LiveText, bands: [Float], of running: KeyboardDictation) {
        guard running === dictation else { return }
        if case .dictating(.starting, _) = stage { stage = .dictating(.recording, since: .now) }
        heard = (text.committed, text.tentative)
        levels.bands = bands
    }

    private func settle(_ text: String, job: String, of ended: KeyboardDictation) {
        guard ended === dictation else { return }
        dictation = nil
        let text = link?.respelling.apply(to: text) ?? text
        guard isShown else {
            if !text.isEmpty { link?.holdWords(text, job: job) }
            return
        }
        if !text.isEmpty { type(text) }
        stop(text.isEmpty ? String(localized: "Didn’t catch anything") : nil)
        // An earlier keyboard's words may have come in meanwhile.
        follow()
    }

    private func refuse(_ refusal: KeyboardDictation.Refusal, of ended: KeyboardDictation) {
        guard ended === dictation else { return }
        dictation = nil
        stop(describe(refusal))
        isRefused = true
    }

    private func describe(_ refusal: KeyboardDictation.Refusal) -> String {
        let reason =
            switch refusal {
            case .microphone: String(localized: "The microphone isn’t allowed yet.")
            case .memory: String(localized: "Not enough memory here.")
            case .language: String(localized: "Apple’s speech model can’t write your language here.")
            case .model: String(localized: "Apple’s speech model isn’t ready yet.")
            case .unavailable: String(localized: "The microphone didn’t open.")
            }
        return String(localized: "\(reason) Tap again to use \(Bundle.main.string("AppName")).")
    }

    // MARK: Through the app

    /// `onSilence`: the app doesn't answer.
    private func ask(_ act: KeyboardLink.Request.Act, onSilence: @escaping () -> Void) {
        guard let link, let job else { return }
        let before = link.status
        link.send(.init(act, job: job))
        asking?.cancel()
        asking = Task { [weak self] in
            try? await Task.sleep(for: Self.answerLimit)
            // Nothing said since, or only about another dictation.
            guard !Task.isCancelled, let self, self.job == job else { return }
            guard link.status == before || link.status.job != job else { return }
            onSilence()
        }
    }

    private func lose() { stop(String(localized: "The dictation was lost. Try again.")) }

    private func open(_ job: String) {
        stage = .ready
        let url = link?.makeLink(scheme: Bundle.main.string("AppURLScheme"), job: job)
        guard let url, openApp(url) else {
            problem = String(localized: "Open \(Bundle.main.string("AppName")) to dictate.")
            return
        }
    }

    /// No dictation runs: the key, and under it `reason` when there is one.
    private func rest(_ reason: String?) {
        stage = .ready
        heard = ("", "")
        levels.bands = []
        problem = reason
        isRefused = false
    }

    private func stop(_ reason: String?) {
        rest(reason)
        // Another job's words may still be on their way.
        if let job, link?.lastJob == job { link?.forgetJob() }
        job = nil
    }

    /// Shows where this keyboard's dictation is, and types its words once they are in.
    private func follow() {
        guard let link else { return }
        let status = link.status
        micOpenUntil = status.isMicOpen ? status.micOpenUntil : nil
        // An earlier keyboard's words may come in now.
        guard dictation == nil, let job = job ?? link.lastJob else { return }
        if let words = link.takeWords(job: job) {
            self.job = job
            type(words)
            return stop(nil)
        }
        guard status.job == job, let now = status.stage else { return }
        switch now {
        case .starting: stage = .dictating(.starting, since: status.since)
        case .recording: stage = .dictating(.recording, since: status.since)
        case .transcribing: stage = .dictating(.transcribing, since: status.since)
        case .done: stop(nil)
        case .empty: stop(String(localized: "Didn’t catch anything"))
        case .failed: stop(String(localized: "Couldn’t dictate. Open the app to see why."))
        }
    }

    private func followHeard() {
        guard let now = link?.heard, now.job == job, stage != .ready else { return }
        heard = (now.committed, now.tentative)
    }
}
