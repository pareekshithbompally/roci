import Client
import Foundation
import Observation
import UI

/// Dictation, one at a time: in the chat composer.
@Observable @MainActor
public final class VoiceViewModel {
    /// A start refused because the microphone is taken: Switch stops `holder`, then runs the start again.
    public struct MicSwitch {
        public let holder: MicHolder
        /// What has the microphone, as the refusal says it.
        public let reason: String
        let then: @MainActor () async -> Void
    }

    /// Which surface shows the dictation: the composer's row, or the HUD over other apps.
    public enum Surface: Sendable {
        case composer, hud
    }

    /// Where the words go.
    private enum Destination {
        case chat(ChatViewModel)
        case app(InsertTarget)
    }

    public let client: any BackendClient
    #if os(macOS)
        /// The speech models the mic's right click offers: the one setting, and the downloads it can start.
        public let speech: DefaultModelsViewModel
        public let onDevice: OnDeviceViewModel
    #endif
    /// The voice conversation, one at a time: it shares the microphone, and what must be asked for it.
    public let conversation = ConversationViewModel()
    private let system: any PermissionServices
    /// Pastes into other apps; nil where there are none (previews, tests of the composer).
    private let inserter: (any TextInserter)?
    /// Brings the app's window forward, for what a dictation started elsewhere must ask there (`micSwitch`, `failure`).
    public var showWindow: @MainActor () -> Void = {}
    /// Stops the meeting recording the way the window does, when a dictation takes the microphone from it.
    var stopRecording: @MainActor () async -> Void = {}

    /// What dictating needs is here; when it isn't, this shows its setup and says no.
    var isReadyToDictate: @MainActor () -> Bool = { true }
    /// What is said may leave for whoever hears it; when it may not yet, this asks and says no.
    var maySend: @MainActor () -> Bool = { true }
    /// Told true as a dictation stops and false once its words are in: iOS lets the app finish them off the screen.
    var keepRunning: @MainActor (Bool) -> Void = { _ in }
    private var isFinishing = false {
        didSet { if isFinishing != oldValue { keepRunning(isFinishing) } }
    }

    /// The row owns the composer's slot: from the mic press until its ending's hold is over.
    public private(set) var isActive = false
    public private(set) var surface: Surface = .composer
    public private(set) var phase: VoicePill.Phase = .starting
    /// Each voice band's newest loudness, for the line to read as it draws: never observed.
    @ObservationIgnored public let levels = HorizonLevels()
    /// What was typed in the chat's box before the dictation, shown before its words.
    private var draft = TokenText()
    /// The live words, firm and still settling; kept while the row leaves.
    public private(set) var committed = ""
    public private(set) var tentative = ""
    /// What has happened to the live words, when they are lost or another device's; nil while all is well.
    public private(set) var liveNotice: String?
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
    /// The chat the last dictation was started from: only its composer shows the row, through the ending's hold.
    private weak var owner: ChatViewModel?
    /// This app can hold a voice conversation, on this computer or with the paired one.
    public private(set) var canConverse: Bool
    private var listening: Task<Void, Never>?
    private var reading: Task<Void, Never>?
    private var holding: Task<Void, Never>?

    #if os(macOS)
        public init(client: any BackendClient, system: any SystemServices, inserter: (any TextInserter)? = nil) {
            self.client = client
            self.system = system
            speech = DefaultModelsViewModel(client: client, system: system)
            onDevice = OnDeviceViewModel(client: client, system: system)
            self.inserter = inserter
            canConverse = client.capabilities().voiceConversation
        }

        /// Reads what the mic's right click offers, as it stands now.
        public func loadSpeechModels() async {
            async let speech: Void = speech.loadSpeech()
            async let onDevice: Void = onDevice.load()
            _ = await (speech, onDevice)
        }
    #else
        public init(client: any BackendClient, system: any PermissionServices) {
            self.client = client
            self.system = system
            inserter = nil
            canConverse = client.capabilities().voiceConversation
        }
    #endif

    isolated deinit {
        listening?.cancel()
        reading?.cancel()
    }

    /// The paired computer said what it can do.
    public func refreshCapabilities() { canConverse = client.capabilities().voiceConversation }

    /// The microphone is in use for a dictation or a conversation of this model's.
    public var isListening: Bool { isCapturing || conversation.isOn }

    /// Capture is under way (the row isn't just holding its ending).
    private var isCapturing: Bool { isActive && ending == nil }

    /// The composer's row is up (a dictation into the chat, or its ending holding).
    public var isPillUp: Bool { isActive && surface == .composer }

    /// `chat`'s dictation is capturing: the chrome around its composer steps away only for this.
    public func isCapturing(in chat: ChatViewModel) -> Bool {
        conversation.isOn(in: chat) || isCapturing && surface == .composer && owner === chat
    }

    /// The row is up in `chat`'s composer: it shows only in the chat the dictation was started from.
    public func isShowing(in chat: ChatViewModel) -> Bool {
        conversation.isOn(in: chat) || isPillUp && owner === chat
    }

    /// The HUD is up over other apps.
    public var isHUDUp: Bool { isActive && surface == .hud }

    #if os(macOS)
        /// How the HUD ends: a check once the words landed, where they're kept when they couldn't.
        public var hudOutcome: DictationHUD.Outcome? {
            switch delivered {
            case .pasted: .pasted
            case .unpasted: .kept(note: VoiceCopy.kept)
            case nil: nil
            }
        }
    #endif

    /// A dictation into another app is listening or transcribing: Esc cancels it from anywhere.
    public var isCapturingAnywhere: Bool { isCapturing && surface == .hud }

    /// What was typed before, then the firm words: the message as it stands, over the composer.
    public var message: String {
        guard hasLiveWords else { return draft.plain }
        var message = draft
        message.append(words: committed)
        return message.plain
    }
    /// The part of `message` typed before.
    public var typed: String { draft.plain }
    /// Words stand over the composer.
    public var hasWords: Bool { hasLiveWords || !draft.isEmpty }
    private var hasLiveWords: Bool { !committed.isEmpty || !tentative.isEmpty }

    /// The words were sent: they are the chat's now, and its box is as it is after any send.
    public var hasSent: Bool { ending == .send && !hasWords }

    /// The words over the composer are now its box's text, set just as it sets them (no tokens, no lines of its own).
    public var landsInBox: Bool {
        guard ending == .box || ending == .send, hasWords else { return false }
        return draft.tokens.isEmpty && !message.contains(where: \.isNewline)
    }

    /// What must be said over the row.
    public var notice: SpokenWords.Notice? {
        VoiceCopy.notice(phase, live: liveNotice, failure: failureReason)
    }

    /// What the row is doing, for VoiceOver.
    public var label: String { VoiceCopy.label(phase, ending: ending, failure: failureReason) }

    // MARK: Commands

    /// Starts dictating into `chat`. The row comes up at once; the microphone warms up under it.
    public func start(into chat: ChatViewModel) async {
        guard isReadyToDictate(), maySend() else { return }
        await start(.chat(chat))
    }

    /// Opens a voice conversation in `chat`, with its full view; refused, it asks for what is missing as dictation does.
    public func converse(in chat: ChatViewModel) async {
        guard !isCapturing, maySend(), conversation.begin(in: chat) else { return }
        do {
            switch try await client.startConversation(chat.conversationInput) {
            case .started(let started): conversation.follow(started)
            case .missingPermission(let kind, let state):
                conversation.withdraw()
                await askForPermission(kind, state) { [weak self] in await self?.converse(in: chat) }
            }
        } catch {
            conversation.withdraw()
            let error = error as? ClientError ?? ClientError(code: .internal, detail: String(describing: error))
            if !askToSwitch(error, then: { [weak self] in await self?.converse(in: chat) }) { failure = error }
        }
    }

    /// The system-wide shortcut: starts dictating into the app in front, or stops and pastes the dictation it started.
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
        listen()
        holding?.cancel()
        self.destination = destination
        if case .chat(let chat) = destination {
            surface = .composer
            owner = chat
            draft = chat.draft
        } else {
            surface = .hud
            owner = nil
            draft = TokenText()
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
        liveNotice = nil
        isActive = true
        awaitingStart = true
        early = []
        earlyStop = nil
        attempt += 1
        let mine = attempt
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
        isFinishing = true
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
        conversation.leave(chat)
        guard owner === chat, isCapturing else { return }
        cancel()
    }

    /// Asks whether to stop what holds the microphone and run `then` (a dictation or a recording refused for it).
    public func askToSwitch(_ error: ClientError, then: @escaping @MainActor () async -> Void) -> Bool {
        guard let holder = error.micHolder else { return false }
        micSwitch = MicSwitch(holder: holder, reason: error.text, then: then)
        return true
    }

    /// Switch: stops what holds the microphone, then starts what was refused once it's free.
    public func confirmSwitch() async {
        guard let request = micSwitch else { return }
        micSwitch = nil
        switch request.holder {
        case .meeting: await stopRecording()
        case .conversation:
            await conversation.close()
            // A paired iPhone's has no view here.
            await client.endConversation()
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

    /// Cancel: nothing changes.
    public func dismissSwitch() {
        micSwitch = nil
    }

    /// A dictation or recording refused because `kind` is missing: never asked, macOS's prompt.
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

    /// Ends what listens, whichever chat it is in: the computer it speaks with is let go of.
    public func stopListening() {
        cancel()
        conversation.end()
    }

    // MARK: Endings

    /// A start refused: the switch question for a taken microphone; otherwise the failure with its way out.
    private func refused(_ error: ClientError, retry: @escaping @MainActor () async -> Void) async {
        // Started from another app: the question or the failure shows in the app's window.
        if surface == .hud { showWindow() }
        if askToSwitch(error, then: retry) { return }
        failure = error
    }

    private func finish(_ ending: DictationEnding, failure: DictationFailure? = nil, text: String) {
        defer { isFinishing = false }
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

    /// The words go where the dictation was started: into its chat (sent, for Send), or pasted into its app.
    private func deliver(_ text: String, dictation: String?, send: Bool) -> Bool {
        switch destination {
        case .chat(let chat):
            fill(chat, with: text, send: send)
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

    /// The words join the chat's draft; for Send it is then sent, as a typed one is.
    private func fill(_ chat: ChatViewModel, with text: String, send: Bool) {
        if hasWords { (committed, tentative) = (text, "") }
        chat.appendDictation(text)
        guard send else { return }
        let before = chat.sentQuestion
        chat.send()
        // Refused, the words stay in the box.
        if chat.sentQuestion != before { (draft, committed, tentative) = (TokenText(), "", "") }
    }

    /// Keeps the row up for `seconds` so its ending can be read, then lets it go.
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
        case .dictationStateChanged(_, let state, _):
            enter(state)
        case .dictationTextChanged(_, let committed, let tentative):
            self.committed = committed
            self.tentative = tentative
        case .dictationLiveLost:
            liveNotice = liveNotice ?? VoiceCopy.liveLost
        case .dictationTakenOver(_, let isMidway):
            liveNotice = VoiceCopy.takenOver(isMidway: isMidway)
        case .dictationEnded(_, let ending, let failure, let text):
            finish(ending, failure: failure, text: text)
        default:
            break
        }
    }

    private func enter(_ state: DictationState) {
        switch state {
        case .starting: phase = .starting
        case .recording: phase = .recording
        case .transcribing: phase = .transcribing
        }
    }

    /// The event stream fell behind: the backend says what runs now.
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
            enter(running.state)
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
            .dictationTakenOver(let id, _), .dictationEnded(let id, _, _, _):
            id
        default: nil
        }
    }
}
