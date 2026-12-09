import Client
import Foundation
import Observation
import UI

/// A meeting's page (docs/plans/meetings.md): Rust's phase and next action, summary, turns, notes, to-dos, recording.
@Observable @MainActor
public final class MeetingViewModel {
    public enum Tab: Hashable, Sendable {
        case summary, transcript, notes, todos
    }

    /// The corner panel the ＋ menu opens.
    public enum Panel: Hashable, Sendable {
        case ask, newTodo
    }

    /// What the phase notice's button does: run on from Rust's next step, stop the running one, or set up AI.
    public enum NoticeAction: Sendable {
        case run, cancel, setUpAI
    }

    public let id: String
    private let client: any BackendClient
    public private(set) var detail: MeetingDetail?
    public var tab = Tab.summary
    /// Transcription's n of total, while it runs.
    public private(set) var progress: (current: Int, total: Int)?
    public var failure: String?
    public let todos: TodosViewModel
    public let playback = AudioPlayback()
    /// The meeting's chat is open in the corner panel.
    private var isAsking = false
    private var listening: Task<Void, Never>?

    public init(client: any BackendClient, id: String) {
        self.client = client
        self.id = id
        todos = TodosViewModel(client: client, meetingId: id)
        // The to-do form and Ask share the corner: opening the form (New To-do, a row's Edit) puts Ask away.
        todos.onFormOpen = { [weak self] in self?.isAsking = false }
    }

    public var title: String {
        guard let title = detail?.title, !title.isEmpty else { return MeetingCopy.untitled }
        return title
    }

    /// The open corner panel: Ask, or the to-do form (New To-do, or a row's Edit).
    public var panel: Panel? {
        get { isAsking ? .ask : todos.isFormOpen ? .newTodo : nil }
        set {
            isAsking = newValue == .ask
            todos.isFormOpen = newValue == .newTodo
        }
    }

    /// The transcript turn the player is in while it plays: the last one that started at or before where it is.
    public var playingTurn: Int? {
        guard playback.isPlaying, let turns = detail?.turns else { return nil }
        let ms = Int(playback.position * 1000)
        return turns.lastIndex { $0.startMs <= ms }
    }

    /// The notice's button: Cancel while a step runs, Set up AI when Rust says so, Run while Rust names a next step.
    public var noticeAction: NoticeAction? {
        guard let detail else { return nil }
        switch detail.phase {
        case .transcribing, .summarizing: return .cancel
        case .failed(_, _, true): return .setUpAI
        default: return detail.nextStep == nil ? nil : .run
        }
    }

    /// Loads the meeting and its to-dos, then follows its changes and its transcription's progress.
    public func load() async {
        await reload()
        await todos.load()
        guard listening == nil else { return }
        let events = client.events()
        listening = Task { [weak self] in
            for await event in events {
                guard let self else { return }
                switch event {
                case .meetingUpdated(let id) where id == self.id: await self.reload()
                case .transcriptionProgressed(let id, let current, let total) where id == self.id:
                    self.progress = (current, total)
                case .lagged: await self.reload()
                default: break
                }
            }
        }
    }

    func reload() async {
        do {
            let detail = try await client.getMeeting(id: id)
            self.detail = detail
            if detail.phase != .transcribing { progress = nil }
            let recording = detail.audioRemovedAt == nil ? detail.recordings.first : nil
            await playback.load(recording.map { client.fileURL(path: $0.path) })
        } catch {
            failure = MeetingCopy.loadFailed
        }
    }

    /// The notice's button: run on, stop the running step, or set up AI.
    public func perform(_ action: NoticeAction) async {
        switch action {
        case .run: await run()
        case .cancel: client.cancelMeeting(id: id)
        case .setUpAI: break
        }
    }

    /// Runs the meeting on from Rust's next step (Re-transcribe too, from a ready meeting); says why it didn't run.
    public func run() async {
        await attempt { self.report(try await self.client.runMeeting(id: self.id)) }
    }

    public func rename(to title: String) async {
        let title = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !title.isEmpty, title != detail?.title else { return }
        await attempt { try await self.client.renameMeeting(id: self.id, title: title) }
    }

    /// Saves the notes document as the editor hands it back.
    public func saveNotes(_ text: String, formatting: Data?) async {
        await attempt { try await self.client.saveMeetingNotes(meetingId: self.id, text: text, formatting: formatting) }
    }

    /// Plays the recording from a transcript turn.
    public func play(fromMs ms: Int) {
        playback.play(from: TimeInterval(ms) / 1000)
    }

    private func report(_ outcome: StepOutcome) {
        switch outcome {
        case .refused: failure = MeetingCopy.alreadyRunning
        case .failed(let error): failure = error
        case .done, .cancelled: failure = nil
        }
    }

    private func attempt(_ work: @escaping () async throws -> Void) async {
        do {
            try await work()
            failure = nil
        } catch {
            failure = MeetingCopy.actionFailed
        }
    }
}
