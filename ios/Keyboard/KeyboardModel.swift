import Client
import Foundation
import Observation
import UI

/// What the keyboard shows and does: it asks the app for a dictation, then types the words the app leaves for it.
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
        link.noteFullAccess()
        job = link.lastJob
        rest(nil)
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
        stopFollowing()
        asking?.cancel()
    }

    private func stopFollowing() {
        for task in following { task.cancel() }
        following = []
    }

    func press(_ key: DictationKeyboard.Key) {
        switch key {
        case .dictate: start()
        case .done: ask(.finish)
        case .cancel: ask(.cancel)
        case .space: type(" ")
        case .newLine: type("\n")
        case .delete: deleteBackward()
        }
    }

    /// Asks the app to listen; when it isn't there to hear, opens it.
    private func start() {
        guard let link else { return }
        let job = UUID().uuidString
        self.job = job
        rest(nil)
        guard link.status.isMicOpen else { return open(job) }
        stage = .dictating(.starting, since: .now)
        ask(.start)
    }

    private func ask(_ act: KeyboardLink.Request.Act) {
        guard let link, let job else { return }
        let before = link.status
        link.send(.init(act, job: job))
        asking?.cancel()
        asking = Task { [weak self] in
            try? await Task.sleep(for: Self.answerLimit)
            // Nothing said since, or only about another dictation.
            guard !Task.isCancelled, let self, self.job == job else { return }
            guard link.status == before || link.status.job != job else { return }
            if act == .start { open(job) } else { stop(String(localized: "The dictation was lost. Try again.")) }
        }
    }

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
    }

    private func stop(_ reason: String?) {
        rest(reason)
        job = nil
        link?.forgetJob()
    }

    /// Shows where this keyboard's dictation is, and types its words once they are in.
    private func follow() {
        guard let link else { return }
        let status = link.status
        micOpenUntil = status.isMicOpen ? status.micOpenUntil : nil
        guard let job else { return }
        if let words = link.takeWords(job: job) {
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
