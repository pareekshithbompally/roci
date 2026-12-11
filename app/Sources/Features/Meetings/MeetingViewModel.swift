import Client
import Foundation
import Observation
import UI

/// A meeting's page (docs/plans/meetings.md): Rust's phase and next action, summary, turns, notes, to-dos, recording.
@Observable @MainActor
public final class MeetingViewModel {
    /// The page's tabs: `meeting` is the summary, chapters and transcript in one (the live transcript while recording).
    public enum Tab: Hashable, Sendable {
        case meeting, notes, todos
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
    /// The transcript's turns read so far, from the first; the rest page in as the page scrolls down.
    public private(set) var turns: [Turn] = []
    /// How many turns the transcript has in all.
    public private(set) var turnCount = 0
    /// A page of turns is being read, under those shown.
    public private(set) var isLoadingTurns = false
    /// The reads of turns, each after the one before (the page's scroll, a find's match).
    private var turnsLoad: Task<Void, Never>?
    /// A read of turns failed: no more are asked for until Try Again or a reload, so a failing read never repeats.
    public private(set) var turnsFailed = false
    /// The match the page scrolls to, set once its turn is read (a new value each time, so the same match scrolls again).
    public private(set) var revealed: Reveal?

    /// A match ready on the page: its scroll target, and a count so a repeat of the same target is still a change.
    public struct Reveal: Equatable {
        public let target: String
        public let count: Int
    }
    public var tab = Tab.meeting
    /// ⌘F's words, its matches on the page, and which of them is current.
    public var findQuery = "" {
        didSet { if findQuery != oldValue { scheduleFind() } }
    }
    /// The find waiting out the typing pause.
    private var pendingFind: Task<Void, Never>?
    public private(set) var matches = MeetingMatches()
    public private(set) var currentMatch: Int?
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
        guard playback.isPlaying else { return nil }
        let ms = Int(playback.position * 1000)
        let index = turns.lastIndex { $0.startMs <= ms }
        // Past the turns read so far, the turn playing isn't on the page yet: nothing is marked.
        return index == turns.count - 1 && turns.count < turnCount ? nil : index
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
                    // The meeting's new phase first, then the recorder, so the page never shows neither.
                    await self.reload()
                    await self.refreshRecorder()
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

    /// The tabs to show: while it records only what fills as it's spoken; after, the meeting, notes and to-dos.
    public var tabs: [Tab] { recording == nil ? [.meeting, .notes, .todos] : [.meeting, .notes] }

    // MARK: Find

    /// The places that match, in the page's order: chapters (`chapter-i`), then turns (`turn-i`); the scroll targets.
    public var matchTargets: [String] {
        matchedChapters.map { "chapter-\($0)" } + matchedTurns.map { "turn-\($0)" }
    }

    /// The chapters and the turns (by their index in the whole transcript) that match.
    private var matchedChapters: [Int] { matches.chapters.indices.filter { matches.chapters[$0].isMatch } }
    private var matchedTurns: [Int] { matches.turns.indices.filter { !matches.turns[$0].isEmpty } }

    /// The current match's scroll target.
    public var currentTarget: String? { currentMatch.map { matchTargets[$0] } }

    /// Reads the turns up to the current match's, then marks it revealed, so the page scrolls once its rows exist.
    public func revealCurrentMatch() async {
        guard let currentMatch, let target = currentTarget else { return }
        if currentMatch >= matchedChapters.count {
            await loadTurns(through: matchedTurns[currentMatch - matchedChapters.count])
        }
        guard target == currentTarget else { return }
        revealed = Reveal(target: target, count: (revealed?.count ?? 0) + 1)
    }

    /// The failed page of turns, read again (the failure line's Try Again).
    public func retryTurns() async {
        turnsFailed = false
        await loadTurns()
    }

    /// The next match (Return), or the one before (⇧Return, `step` −1), wrapping round; from none, the first or last.
    public func stepMatch(_ step: Int = 1) {
        let count = matchTargets.count
        guard count > 0 else { return }
        currentMatch = currentMatch.map { ($0 + step + count) % count } ?? (step < 0 ? count - 1 : 0)
    }

    /// Find runs only on the stored meeting: while it records, the page shows the live draft, which it doesn't search.
    public var canFind: Bool { recording == nil }

    /// Finds after the typing pause, as every search field does.
    private func scheduleFind() {
        pendingFind?.cancel()
        pendingFind = Task { [weak self] in
            try? await Task.sleep(for: Motion.searchDebounce)
            guard !Task.isCancelled, let self else { return }
            await find(typed: true)
        }
    }

    /// Finds the query: typed, it shows the Meeting tab at the first match; again after a reload, it keeps its place.
    private func find(typed: Bool = false) async {
        let query = findQuery
        let found =
            query.isEmpty || !canFind ? MeetingMatches() : (try? await client.findInMeeting(id: id, query: query))
        guard query == findQuery else { return }
        if typed, !query.isEmpty { tab = .meeting }
        matches = found ?? MeetingMatches()
        let count = matchTargets.count
        currentMatch = count == 0 ? nil : typed ? 0 : min(currentMatch ?? 0, count - 1)
    }

    func reload() async {
        do {
            let detail = try await client.getMeeting(id: id)
            self.detail = detail
            // The first page as Rust has it now; later pages read stay while the transcript keeps its length.
            turns = detail.turnCount == turnCount ? detail.turns + turns.dropFirst(detail.turns.count) : detail.turns
            turnCount = detail.turnCount
            turnsFailed = false
            // Notes with no edit on its way take Rust's copy, which may have changed elsewhere.
            if notes == savedNotes {
                notes = detail.notes.text
                savedNotes = notes
            }
            if failure == MeetingCopy.loadFailed { failure = nil }
            if detail.phase != .transcribing { progress = nil }
            // A file still being written isn't played: after Stop it is new to the player, so it loads whole.
            let playable = detail.audioRemovedAt == nil && detail.phase != .recording
            await playback.load(playable ? detail.recordings.first.map { client.fileURL(path: $0.path) } : nil)
            // A changed meeting (chapters arriving, a re-transcribe) moves the matches; they're found again.
            if !findQuery.isEmpty { await find() }
        } catch {
            failure = MeetingCopy.loadFailed
        }
    }

    /// The paging the transcript follows: the next turns once its end is near.
    public var turnPaging: Paging {
        Paging(hasMore: turns.count < turnCount && !turnsFailed, isLoading: isLoadingTurns) { [weak self] in
            Task { await self?.loadTurns() }
        }
    }

    /// Reads the turns after those shown: the next page, or every page through turn `index`; one read at a time.
    public func loadTurns(through index: Int? = nil) async {
        let previous = turnsLoad
        let load = Task { [weak self] in
            await previous?.value
            await self?.readTurns(through: index)
        }
        turnsLoad = load
        isLoadingTurns = true
        await load.value
        if turnsLoad == load { isLoadingTurns = false }
    }

    /// Pages of turns until turn `index` is read (nil: one page), or the transcript ends.
    private func readTurns(through index: Int?) async {
        let last = index ?? turns.count
        while turns.count <= last, turns.count < turnCount, !turnsFailed, !Task.isCancelled {
            let from = turns.count
            guard
                let page = try? await client.getMeetingTurns(id: id, from: from, limit: Paging.transcriptPageSize),
                !page.turns.isEmpty
            else {
                turnsFailed = true
                return
            }
            // A reload in the meantime read its own first page.
            guard turns.count == from else { return }
            turns += page.turns
            turnCount = page.total
        }
    }

    /// Released from memory: its listeners, reads and player stop (the shell saves its notes first).
    func stop() {
        listening?.cancel()
        listening = nil
        pendingFind?.cancel()
        turnsLoad?.cancel()
        playback.pause()
        todos.stop()
    }

    /// Whether notes written here haven't reached Rust yet.
    var hasUnsavedNotes: Bool { notes != savedNotes }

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
        if !tabs.contains(tab) { tab = .meeting }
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

    /// `part` of the meeting written in `format` (Copy and Export); nil, with a failure note, when it can't be.
    public func exportText(_ format: MeetingExport.Format, _ part: MeetingExport.Part) async -> String? {
        do {
            let text = try await client.exportMeeting(id: id, format: format, part: part)
            failure = nil
            return text
        } catch {
            failure = MeetingCopy.actionFailed
            return nil
        }
    }

    /// The meeting's recording on disk, when it has one.
    public var recordingURL: URL? { detail?.recordings.first.map { client.fileURL(path: $0.path) } }

    private func attempt(_ work: @escaping () async throws -> Void) async {
        do {
            try await work()
            failure = nil
        } catch {
            failure = MeetingCopy.actionFailed
        }
    }
}
