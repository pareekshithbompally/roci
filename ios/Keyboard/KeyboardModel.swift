import Client
import Foundation
import Observation
import UI

/// What the keyboard shows and does: it asks the app for a dictation, then types the words the app leaves for it.
@Observable @MainActor
final class KeyboardModel {
    private(set) var stage = DictationKeyboard.Stage.ready
    private(set) var note: String?
    private(set) var canDictate = false
    private(set) var needsSwitchKey = false

    private let link = KeyboardLink(group: Bundle.main.string("AppGroup"))
    private let type: (String) -> Void
    private let deleteBackward: () -> Void
    private let openApp: (URL) -> Bool
    /// The dictation this keyboard asked for.
    private var job: String?
    private var following: Task<Void, Never>?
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
        case .dictating(.recording, _): String(localized: "Recording")
        case .dictating(.transcribing, _): String(localized: "Transcribing")
        case .dictating: String(localized: "Starting")
        }
    }

    func appear(hasFullAccess: Bool, needsSwitchKey: Bool) {
        self.needsSwitchKey = needsSwitchKey
        canDictate = hasFullAccess && link != nil
        guard canDictate, let link else {
            note = String(localized: "To dictate, turn on Allow Full Access for this keyboard in Settings.")
            return
        }
        note = nil
        link.noteFullAccess()
        job = link.lastJob
        stage = .ready
        follow()
        following = Task { [weak self] in for await _ in link.statusChanges() { self?.follow() } }
    }

    func disappear() {
        following?.cancel()
        asking?.cancel()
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
        note = nil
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
            note = String(localized: "Open \(Bundle.main.string("AppName")) to dictate.")
            return
        }
    }

    private func stop(_ reason: String?) {
        stage = .ready
        note = reason
        job = nil
        link?.forgetJob()
    }

    /// Shows where this keyboard's dictation is, and types its words once they are in.
    private func follow() {
        guard let link, let job else { return }
        if let words = link.takeWords(job: job) {
            type(words)
            return stop(nil)
        }
        let status = link.status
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
}
