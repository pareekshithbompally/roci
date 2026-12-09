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
    /// The notes as written on this page, ahead of Rust's copy (`savedNotes`) until they save.
    public private(set) var notes = ""
    private var savedNotes = ""
    /// The pause after the last edit, then the save chain, each save after the one before.
    private var notesPause: Task<Void, Never>?
    private var notesSave: Task<Void, Never>?
    /// Why the notes last failed to save, until they do.
    public private(set) var notesFailure: String?
    public let todos: TodosViewModel
    public let playback = AudioPlayback()
    /// While this meeting records: the time recorded as of `since`, when it last ran on (nil while paused).
    public private(set) var recording: (recorded: Duration, since: Date?)?
    /// The recording's level bars (0…1), while it records.
    public private(set) var levels: [Float] = []
    /// The live transcript: its turns so far, the words still being revised, and why it stopped if it did.
    public private(set) var live = LiveDraft()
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

    /// Loads the meeting, its to-dos and its recorder, then follows its changes, recording and transcription's progress.
    public func load() async {
        await reload()
        await refreshRecorder()
        // A meeting that is recording opens on its live transcript.
        if recording != nil { tab = .transcript }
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
                case .recordingStarted(let id) where id == self.id, .recordingStopped(let id) where id == self.id:
                    // Starting and stopping move the meeting's phase too.
                    await self.refreshRecorder()
                    await self.reload()
                case .recordingPauseChanged(let id, _) where id == self.id:
                    await self.refreshRecorder()
                case .liveTextUpdated(let id, _, _) where id == self.id:
                    await self.refreshLive()
                case .levelFrameMeasured(let levels, _, _) where self.recording != nil:
                    self.levels = levels.map { Float($0) / Float(UInt8.max) }
                case .lagged:
                    await self.reload()
                    await self.refreshRecorder()
                default: break
                }
            }
        }
    }

    func reload() async {
        do {
            let detail = try await client.getMeeting(id: id)
            self.detail = detail
            // Notes with no edit on its way take Rust's copy, which may have changed elsewhere.
            if notes == savedNotes {
                notes = detail.notes.text
                savedNotes = notes
            }
            if failure == MeetingCopy.loadFailed { failure = nil }
            if detail.phase != .transcribing { progress = nil }
            let recording = detail.audioRemovedAt == nil ? detail.recordings.first : nil
            await playback.load(recording.map { client.fileURL(path: $0.path) })
        } catch {
            failure = MeetingCopy.loadFailed
        }
    }

    /// Stops the step that runs; what was saved stays, and the notice offers it again.
    public func cancel() {
        client.cancelMeeting(id: id)
    }

    // MARK: Recording

    /// The recorder's state for this meeting, and its live transcript while it records.
    func refreshRecorder() async {
        if case .recording(let id, let recorded, let paused, _)? = try? await client.getRecorderState(), id == self.id {
            recording = (recorded, paused ? nil : Date())
            await refreshLive()
        } else {
            recording = nil
            levels = []
        }
    }

    private func refreshLive() async {
        let draft = await client.getLiveDraft()
        if draft.meetingId == id { live = draft }
    }

    public func pauseRecording() async {
        await client.pauseRecording()
    }

    public func resumeRecording() async {
        await attempt { try await self.client.resumeRecording() }
    }

    /// Stops the recording; `saveForLater` keeps it to transcribe later, else the pipeline runs on at once.
    public func stopRecording(saveForLater: Bool) async {
        await attempt { _ = try await self.client.stopRecording(saveForLater: saveForLater) }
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

    /// Takes an edit to the notes; they save once writing pauses.
    public func editNotes(_ text: String) {
        notes = text
        notesPause?.cancel()
        notesPause = Task {
            try? await Task.sleep(for: Motion.saveDebounce)
            if !Task.isCancelled { await saveNotes() }
        }
    }

    /// Saves the notes now if Rust doesn't have them yet, after any save on its way; a failed one is tried again.
    public func saveNotes() async {
        notesPause?.cancel()
        let previous = notesSave
        let save = Task {
            await previous?.value
            await writeNotes()
        }
        notesSave = save
        await save.value
    }

    private func writeNotes() async {
        let text = notes
        guard text != savedNotes else { return }
        do {
            try await client.saveMeetingNotes(meetingId: id, text: text)
            savedNotes = text
            notesFailure = nil
        } catch {
            notesFailure = MeetingCopy.notesNotSaved
        }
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
