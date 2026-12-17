import Client
import Foundation
import Observation
import UI

/// Dictation, one at a time (there is one microphone): in the chat composer, where Stop and Send put the words into the
/// chat they were started from, or anywhere on the Mac, where the system-wide shortcut starts it, the HUD shows it and
/// the words are pasted into the app it started in (`TextInserter`). Its state comes from the backend's `dictation…`
/// events, its voice bands from `dictationLevels()` into `levels`; the question when the microphone is taken is
/// `micSwitch`.
@Observable @MainActor
public final class VoiceViewModel {
    /// A start refused because the microphone is taken: Switch stops `holder`, then runs the start again.
    public struct MicSwitch {
        public let holder: MicHolder
        /// What has the microphone, as the refusal says it.
        public let reason: String
        let then: @MainActor () async -> Void
    }

    /// Which surface shows the dictation: the composer's pill, or the HUD over other apps.
    public enum Surface: Sendable {
        case composer, hud
    }

    /// Where the words go.
    private enum Destination {
        case chat(ChatViewModel)
        case app(InsertTarget)
    }

    public let client: any BackendClient
    /// The speech models the mic's right click offers: the one setting, and the downloads it can start.
    public let speech: DefaultModelsViewModel
    public let onDevice: OnDeviceViewModel
    private let system: any SystemServices
    /// Pastes into other apps; nil where there are none (previews, tests of the composer).
    private let inserter: (any TextInserter)?
    /// Brings the app's window forward, for what a dictation started elsewhere must ask there (`micSwitch`, `failure`).
    public var showWindow: @MainActor () -> Void = {}
    /// Stops the meeting recording the way the window does, when a dictation takes the microphone from it.
    var stopRecording: @MainActor () async -> Void = {}

    /// The pill owns the composer's slot: from the mic press until its ending's hold is over.
    public private(set) var isActive = false
    public private(set) var surface: Surface = .composer
    public private(set) var phase: VoicePill.Phase = .starting
    /// Each voice band's newest loudness, for the line to read as it draws: never observed, so a reading (about 60 a
    /// second) changes no state here.
    @ObservationIgnored public let levels = HorizonLevels()
    /// The live words, firm and still settling; kept while the pill leaves.
    public private(set) var committed = ""
    public private(set) var tentative = ""
    public private(set) var liveLost = false
    /// The speech model this dictation runs on, read as it starts.
    public private(set) var model: ModelCredit?
    /// When the dictation started recording (its first `recording` state's `changedAt`); the pill's clock counts from
    /// it.
    public private(set) var startedAt: Date?
    /// How the last dictation ended; nil while it runs.
    public private(set) var ending: DictationEnding?
    /// Where the last dictation into another app went, once its paste is settled; the HUD shows it before it leaves.
    public private(set) var delivered: InsertOutcome?
    /// The microphone is taken: the window asks whether to switch.
    public private(set) var micSwitch: MicSwitch?
    /// A dictation or recording refused for a permission macOS won't ask for again: the window offers System Settings.
    public private(set) var permissionOffer: PermissionKind?
    /// Why the last dictation failed; nil for every other ending.
    public private(set) var failureReason: DictationFailure?
    /// A dictation that couldn't start: the window shows it with its way out.
    public var failure: ClientError?

    /// The dictation on screen: the id `startDictation` returned. Only its events count.
    private var id: String?
    /// The one before it, whose paste may still be settling.
    private var lastId: String?
    /// A start runs again after macOS's prompt: still missing then, it's offered System Settings, not prompted again.
    private var retryingAfterPrompt = false
    /// `startDictation` hasn't answered yet: events that come before its answer wait in `early` for the id.
    private var awaitingStart = false
    private var early: [AppEvent] = []
    /// Counts starts; a cancel before the answer moves it on, so that answer is cancelled when it comes.
    private var attempt = 0
    /// Stop pressed before `startDictation` answered: applied to the id once it does.
    private var earlyStop: DictationIntent?
    /// Switch waits here for the dictation it stopped to end (`dictationEnded`), so the microphone is free.
    private var switching: (id: String, ended: CheckedContinuation<Void, Never>)?
    private var intent: DictationIntent = .box
    private var destination: Destination?
    /// The chat the last dictation was started from: only its composer shows the pill, through the ending's hold.
    /// Nil for a dictation into another app, which belongs to no page.
    private weak var owner: ChatViewModel?
    /// Send's words, held until the pill has left (`pillGone`), so the message never races it.
    private var pendingSend: (chat: ChatViewModel, text: String)?
    private var listening: Task<Void, Never>?
    private var reading: Task<Void, Never>?
    private var holding: Task<Void, Never>?

    public init(client: any BackendClient, system: any SystemServices, inserter: (any TextInserter)? = nil) {
        self.client = client
        self.system = system
        speech = DefaultModelsViewModel(client: client, system: system)
        onDevice = OnDeviceViewModel(client: client, system: system)
        self.inserter = inserter
    }

    /// Reads what the mic's right click offers, as it stands now.
    public func loadSpeechModels() async {
        async let speech: Void = speech.loadSpeech()
        async let onDevice: Void = onDevice.load()
        _ = await (speech, onDevice)
    }

    /// Capture is under way (the pill isn't just holding its ending).
    private var isCapturing: Bool { isActive && ending == nil }

    /// The composer's pill is up (a dictation into the chat, or its ending holding).
    public var isPillUp: Bool { isActive && surface == .composer }

    /// `chat`'s dictation is capturing (no ending yet): the chrome around its composer steps away only for this, not
    /// for the pill's hold.
    public func isCapturing(in chat: ChatViewModel) -> Bool { isCapturing && surface == .composer && owner === chat }

    /// The pill is up in `chat`'s composer: it shows only in the chat the dictation was started from.
    public func isShowing(in chat: ChatViewModel) -> Bool { isPillUp && owner === chat }

    /// The HUD is up over other apps.
    public var isHUDUp: Bool { isActive && surface == .hud }

    /// How the HUD ends: a check once the words landed, where they're kept when they couldn't.
    public var hudOutcome: DictationHUD.Outcome? {
        switch delivered {
        case .pasted: .pasted
        case .unpasted: .kept(note: VoiceCopy.kept)
        case nil: nil
        }
    }

    /// A dictation into another app is listening or transcribing: Esc cancels it from anywhere.
    public var isCapturingAnywhere: Bool { isCapturing && surface == .hud }

    /// How the pill leaves: lifted with a sent message, else settling down.
    public var exit: VoicePill.Exit { (ending ?? (intent == .send ? .send : .box)) == .send ? .lift : .settle }

    /// What the pill is doing, for VoiceOver.
    public var label: String { VoiceCopy.label(phase, ending: ending, failure: failureReason) }

    /// Seconds recorded at `date`.
    public func elapsed(at date: Date) -> TimeInterval {
        startedAt.map { max(0, date.timeIntervalSince($0)) } ?? 0
    }

    // MARK: Commands

    /// Starts dictating into `chat`. The pill comes up at once; the microphone warms up under it.
    public func start(into chat: ChatViewModel) async {
        await start(.chat(chat))
    }

    /// The system-wide shortcut: starts dictating into the app in front, or stops and pastes the dictation it started.
    /// Without the access pasting needs, it asks for that instead (macOS's own request, leading to System Settings).
    public func toggleAnywhere() async {
        if isCapturing {
            if surface == .hud { stop(.box) }
            return
        }
        guard let inserter else { return }
        for permission in [SystemPermission.accessibility, .postEvents] {
            guard await system.access(permission) == .askable else { continue }
            _ = await system.requestAccess(permission)
            return
        }
        await start(.app(inserter.captureTarget()))
    }

    private func start(_ destination: Destination) async {
        guard !isCapturing else { return }
        // A Send still waiting for the last pill to leave goes out now, before this one takes the slot.
        pillGone()
        listen()
        holding?.cancel()
        self.destination = destination
        if case .chat(let chat) = destination {
            surface = .composer
            owner = chat
        } else {
            surface = .hud
            owner = nil
        }
        id = nil
        intent = .box
        ending = nil
        failureReason = nil
        delivered = nil
        phase = .starting
        levels.bands = []
        committed = ""
        tentative = ""
        liveLost = false
        startedAt = nil
        model = nil
        isActive = true
        awaitingStart = true
        early = []
        earlyStop = nil
        attempt += 1
        let mine = attempt
        // Read beside the start, never holding it up; a later dictation's start leaves this one's answer unused.
        Task {
            let chosen = await client.chosenSpeechModel()
            if mine == attempt { model = chosen }
        }
        do {
            let started: String
            switch try await client.startDictation() {
            case .started(let id): started = id
            case .missingPermission(let kind, let state):
                // Nothing was claimed.
                guard mine == attempt else { return }
                awaitingStart = false
                finish(.cancelled, text: "")
                if surface == .hud { showWindow() }
                await askForPermission(kind, state) { [weak self] in await self?.start(destination) }
                return
            }
            // Cancelled before the answer (or another start since): this one goes at once.
            guard mine == attempt else {
                client.cancelDictation(id: started)
                return
            }
            awaitingStart = false
            id = started
            let missed = early
            early = []
            for event in missed where event.dictationId == started { apply(event) }
            if let intent = earlyStop, isCapturing { client.stopDictation(id: started, intent: intent) }
        } catch let error as ClientError {
            guard mine == attempt else { return }
            awaitingStart = false
            finish(.cancelled, text: "")
            await refused(error) { [weak self] in await self?.start(destination) }
        } catch {
            guard mine == attempt else { return }
            awaitingStart = false
            finish(.cancelled, text: "")
        }
    }

    /// Stop: the words are finished, then go into the box (`.box`) or are sent (`.send`).
    public func stop(_ intent: DictationIntent) {
        guard isCapturing else { return }
        self.intent = intent
        if let id {
            client.stopDictation(id: id, intent: intent)
        } else if awaitingStart {
            earlyStop = intent
        }
    }

    /// Ends the dictation at once, whatever it is doing; nothing is kept and the draft is left as it was.
    public func cancel() {
        if let id { client.cancelDictation(id: id) }
        if awaitingStart {
            awaitingStart = false
            early = []
            attempt += 1
        }
        if isCapturing { finish(.cancelled, text: "") }
    }

    /// `chat`'s page has gone: a dictation started from it is cancelled. Leaving any other chat changes nothing.
    public func leave(_ chat: ChatViewModel) {
        // Its page went before the pill had left: a waiting Send stays in the draft, never lost or sent elsewhere.
        if let pending = pendingSend, pending.chat === chat {
            pendingSend = nil
            chat.appendDictation(pending.text)
        }
        guard owner === chat, isCapturing else { return }
        cancel()
    }

    /// Asks whether to stop what holds the microphone and run `then` (a dictation or a recording refused for it).
    /// False when `error` isn't about the microphone being taken.
    public func askToSwitch(_ error: ClientError, then: @escaping @MainActor () async -> Void) -> Bool {
        guard let holder = error.micHolder else { return false }
        micSwitch = MicSwitch(holder: holder, reason: error.text, then: then)
        return true
    }

    /// Switch: stops what holds the microphone, then starts what was refused once it's free: after the recording has
    /// stopped, or after the dictation's `dictationEnded`.
    public func confirmSwitch() async {
        guard let request = micSwitch else { return }
        micSwitch = nil
        switch request.holder {
        case .meeting: await stopRecording()
        case .dictation:
            listen()
            var holder = id
            if holder == nil { holder = await client.getDictationState()?.id }
            if let holder {
                await withCheckedContinuation { ended in
                    switching = (holder, ended)
                    if holder == id { cancel() } else { client.cancelDictation(id: holder) }
                }
            }
        }
        await request.then()
    }

    /// The composer's pill has finished leaving (its removal's completion): a waiting Send goes out now.
    public func pillGone() {
        guard let pending = pendingSend else { return }
        pendingSend = nil
        pending.chat.appendDictation(pending.text)
        pending.chat.send()
    }

    /// Cancel: nothing changes.
    public func dismissSwitch() {
        micSwitch = nil
    }

    /// A dictation or recording refused because `kind` is missing: never asked, macOS's prompt, then `retry` exactly
    /// once; refused (or still missing on that retry), the System Settings offer (`permissionOffer`). Declined at the
    /// prompt, nothing more.
    public func askForPermission(
        _ kind: PermissionKind, _ state: PermissionState, retry: @escaping @MainActor () async -> Void
    ) async {
        if state == .needsRequest, !retryingAfterPrompt {
            guard await system.requestAccess(SystemPermission(kind)) == .allowed else { return }
            retryingAfterPrompt = true
            await retry()
            retryingAfterPrompt = false
            return
        }
        permissionOffer = kind
    }

    /// Open System Settings: its pane for the missing permission.
    public func openPermissionSettings() {
        if let pane = permissionOffer.map(SystemSettingsPane.init) { system.openSettings(pane) }
        permissionOffer = nil
    }

    /// Cancel: nothing changes.
    public func dismissPermissionOffer() {
        permissionOffer = nil
    }

    // MARK: Endings

    /// A start refused: the switch question for a taken microphone; otherwise the failure with its way out. (A missing
    /// permission isn't an error: `askForPermission`.)
    private func refused(_ error: ClientError, retry: @escaping @MainActor () async -> Void) async {
        // Started from another app: the question or the failure shows in the app's window.
        if surface == .hud { showWindow() }
        if askToSwitch(error, then: retry) { return }
        failure = error
    }

    private func finish(_ ending: DictationEnding, failure: DictationFailure? = nil, text: String) {
        let finished = id
        lastId = id ?? lastId
        id = nil
        self.ending = ending
        failureReason = failure
        var awaitsPaste = false
        switch ending {
        case .box, .send:
            awaitsPaste = deliver(text, dictation: finished, send: ending == .send)
            phase = .done
        case .empty: phase = .empty
        case .failed: phase = .failed
        // The composer's line ends on the processing teal, as a finished one does; the HUD keeps its width as it leaves.
        case .cancelled: if surface == .composer { phase = .done }
        }
        destination = nil
        // A paste into another app holds the HUD until it's settled, then shows where the words went (`delivered`).
        if !awaitsPaste { hold(Self.hold(ending)) }
    }

    /// The words go where the dictation was started: into its chat (sent, for Send), or pasted into its app. Words
    /// that can't be pasted are kept (the clipboard, Dictations) and the backend's notice says where. True when the
    /// ending waits for the paste.
    private func deliver(_ text: String, dictation: String?, send: Bool) -> Bool {
        switch destination {
        case .chat(let chat):
            // Sent words wait for the pill to leave (`pillGone`); words for the box land at once.
            if send { pendingSend = (chat, text) } else { chat.appendDictation(text) }
            return false
        case .app(let target):
            guard let inserter else { return false }
            Task {
                let outcome = await inserter.insert(text, into: target)
                // A dictation started since owns the HUD now.
                if ending != nil, lastId == dictation {
                    delivered = outcome
                    hold(outcome == .pasted ? Motion.Voice.Hold.pasted : Motion.Voice.Hold.kept)
                }
                // Off the main thread: the notice asks the platform back (`CallbackThread`).
                if case .unpasted = outcome, let dictation {
                    await client.noteDictationUnpasted(id: dictation, text: text)
                }
            }
            return true
        case nil:
            return false
        }
    }

    /// Keeps the pill up for `seconds` so its ending can be read, then lets it go.
    private func hold(_ seconds: TimeInterval) {
        holding?.cancel()
        guard seconds > 0 else {
            isActive = false
            return
        }
        holding = Task { [weak self] in
            try? await Task.sleep(for: .seconds(seconds))
            guard !Task.isCancelled else { return }
            self?.isActive = false
        }
    }

    private static func hold(_ ending: DictationEnding) -> TimeInterval {
        switch ending {
        case .box: Motion.Voice.Hold.box
        case .send: Motion.Voice.Hold.send
        case .empty: Motion.Voice.Hold.empty
        case .failed: Motion.Voice.Hold.failed
        case .cancelled: Motion.Voice.Hold.cancelled
        }
    }

    // MARK: Events

    private func listen() {
        guard listening == nil else { return }
        let events = client.events()
        listening = Task { [weak self] in
            for await event in events {
                self?.receive(event)
            }
        }
        let frames = client.dictationLevels()
        reading = Task { [weak self] in
            for await frame in frames {
                guard let self, self.isCapturing, frame.id == self.id else { continue }
                self.levels.bands = [frame.low, frame.middle, frame.high]
            }
        }
    }

    private func receive(_ event: AppEvent) {
        if case .lagged = event {
            Task { await repair() }
            return
        }
        guard let eventId = event.dictationId else { return }
        if case .dictationEnded = event, let switching, switching.id == eventId {
            self.switching = nil
            switching.ended.resume()
        }
        // Before `startDictation` answers, its id isn't known yet: the events wait for it.
        if awaitingStart, id == nil {
            early.append(event)
            return
        }
        guard isCapturing, eventId == id else { return }
        apply(event)
    }

    /// An event of the dictation on screen.
    private func apply(_ event: AppEvent) {
        switch event {
        case .dictationStateChanged(_, let state, let changedAt):
            enter(state, at: changedAt)
        case .dictationTextChanged(_, let committed, let tentative):
            self.committed = committed
            self.tentative = tentative
        case .dictationLiveLost:
            liveLost = true
        case .dictationEnded(_, let ending, let failure, let text):
            finish(ending, failure: failure, text: text)
        default:
            break
        }
    }

    private func enter(_ state: DictationState, at changedAt: Date) {
        switch state {
        case .starting: phase = .starting
        case .recording:
            phase = .recording
            if startedAt == nil { startedAt = changedAt }
        case .transcribing: phase = .transcribing
        }
    }

    /// The event stream fell behind: the backend says what runs now. The dictation on screen carries on from its state
    /// when it's still running; when it isn't, its ending was missed and the pill ends as failed. A Switch waiting for a
    /// dictation that has gone goes on.
    private func repair() async {
        let shown = id
        let running = await client.getDictationState()
        if let switching, running?.id != switching.id {
            self.switching = nil
            switching.ended.resume()
        }
        // Another dictation started while the backend answered: the answer is about the one before.
        guard isCapturing, let id, id == shown else { return }
        if let running, running.id == id {
            enter(running.state, at: running.changedAt)
        } else {
            finish(.failed, text: "")
        }
    }
}

extension SystemPermission {
    /// The app's permission for a backend one: asked through the one `SystemServices.requestAccess`.
    fileprivate init(_ kind: PermissionKind) {
        switch kind {
        case .microphone: self = .microphone
        case .systemAudio: self = .systemAudio
        }
    }
}

extension SystemSettingsPane {
    /// Where System Settings turns a backend permission on.
    init(_ kind: PermissionKind) {
        switch kind {
        case .microphone: self = .microphone
        case .systemAudio: self = .systemAudio
        }
    }
}

extension AppEvent {
    /// The dictation an event is about; nil for every other event.
    fileprivate var dictationId: String? {
        switch self {
        case .dictationStateChanged(let id, _, _), .dictationTextChanged(let id, _, _), .dictationLiveLost(let id),
            .dictationEnded(let id, _, _, _):
            id
        default: nil
        }
    }
}
