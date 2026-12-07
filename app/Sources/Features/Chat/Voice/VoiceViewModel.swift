import Client
import Foundation
import Observation
import UI

/// Dictation in the chat composer, one per window (there is one microphone): the pill's state from the backend's
/// `dictation…` events, Stop and Send putting the words into the chat they were started from, and the question when
/// the microphone is taken (`micSwitch`).
@Observable @MainActor
public final class VoiceViewModel {
    /// A start refused because the microphone is taken: Switch stops `holder`, then runs the start again.
    public struct MicSwitch {
        public let holder: MicHolder
        /// What has the microphone, as the refusal says it.
        public let reason: String
        let then: @MainActor () async -> Void
    }

    public let client: any BackendClient
    private let system: any SystemServices
    /// Stops the meeting recording the way the window does, when a dictation takes the microphone from it.
    var stopRecording: @MainActor () async -> Void = {}

    /// The pill owns the composer's slot: from the mic press until its ending's hold is over.
    public private(set) var isActive = false
    public private(set) var phase: VoicePill.Phase = .starting
    /// Each voice band's loudness, dBFS.
    public private(set) var bands: [Float] = []
    /// The live words, firm and still settling; kept while the pill leaves.
    public private(set) var committed = ""
    public private(set) var tentative = ""
    public private(set) var liveLost = false
    /// When the microphone started delivering; the pill's clock counts from it.
    public private(set) var startedAt: Date?
    /// How the last dictation ended; nil while it runs.
    public private(set) var ending: DictationEnding?
    /// The microphone is taken: the window asks whether to switch.
    public private(set) var micSwitch: MicSwitch?
    /// A dictation that couldn't start: the window shows it with its way out.
    public var failure: ClientError?

    /// The pill's clock ticks this often, seconds.
    static let clockTick: TimeInterval = 1

    /// The dictation on screen, once its id is known.
    private var id: String?
    /// The one before it, whose late events are never taken for the next one's.
    private var lastId: String?
    /// `startDictation` hasn't answered yet; its first event names the dictation.
    private var awaitingStart = false
    /// Cancelled before `startDictation` answered: the dictation it starts is cancelled at once.
    private var cancelledEarly = false
    private var intent: DictationIntent = .box
    /// The chat the words go into.
    private var target: ChatViewModel?
    private var listening: Task<Void, Never>?
    private var holding: Task<Void, Never>?

    public init(client: any BackendClient, system: any SystemServices) {
        self.client = client
        self.system = system
    }

    /// Capture is under way (the pill isn't just holding its ending).
    private var isCapturing: Bool { isActive && ending == nil }

    /// How the pill leaves: lifted with a sent message, else settling down.
    public var exit: VoicePill.Exit { (ending ?? (intent == .send ? .send : .box)) == .send ? .lift : .settle }

    /// What the pill is doing, for VoiceOver.
    public var label: String { VoiceCopy.label(phase, ending: ending) }

    /// Seconds recorded at `date`.
    public func elapsed(at date: Date) -> TimeInterval {
        startedAt.map { max(0, date.timeIntervalSince($0)) } ?? 0
    }

    // MARK: Commands

    /// Starts dictating into `chat`. The pill comes up at once; the microphone warms up under it.
    public func start(into chat: ChatViewModel) async {
        guard !isCapturing else { return }
        listen()
        holding?.cancel()
        target = chat
        id = nil
        intent = .box
        ending = nil
        phase = .starting
        bands = []
        committed = ""
        tentative = ""
        liveLost = false
        startedAt = nil
        isActive = true
        awaitingStart = true
        cancelledEarly = false
        do {
            let started = try await client.startDictation()
            awaitingStart = false
            if cancelledEarly {
                lastId = started
                client.cancelDictation()
            } else if id == nil {
                id = started
            }
        } catch let error as ClientError {
            awaitingStart = false
            guard !cancelledEarly else { return }
            finish(.cancelled, text: "")
            await refused(error) { [weak self] in await self?.start(into: chat) }
        } catch {
            awaitingStart = false
            finish(.cancelled, text: "")
        }
    }

    /// Stop: the words are finished, then go into the box (`.box`) or are sent (`.send`).
    public func stop(_ intent: DictationIntent) {
        guard isCapturing else { return }
        self.intent = intent
        client.stopDictation(intent: intent)
    }

    /// Ends the dictation at once, whatever it is doing; nothing is kept and the draft is left as it was.
    public func cancel() {
        client.cancelDictation()
        if awaitingStart { cancelledEarly = true }
        if isCapturing { finish(.cancelled, text: "") }
    }

    /// Asks whether to stop what holds the microphone and run `then` (a dictation or a recording refused for it).
    /// False when `error` isn't about the microphone being taken.
    public func askToSwitch(_ error: ClientError, then: @escaping @MainActor () async -> Void) -> Bool {
        guard let holder = error.micHolder else { return false }
        micSwitch = MicSwitch(holder: holder, reason: error.text, then: then)
        return true
    }

    /// Switch: stops what holds the microphone, then starts what was refused.
    public func confirmSwitch() async {
        guard let request = micSwitch else { return }
        micSwitch = nil
        switch request.holder {
        case .meeting: await stopRecording()
        case .dictation: cancel()
        }
        await request.then()
    }

    /// Cancel: nothing changes.
    public func dismissSwitch() {
        micSwitch = nil
    }

    // MARK: Endings

    /// A start refused: the switch question for a taken microphone; macOS's prompt when access was never asked (then
    /// the start again); otherwise the failure with its way out.
    private func refused(_ error: ClientError, retry: @escaping @MainActor () async -> Void) async {
        if askToSwitch(error, then: retry) { return }
        if error.code == .micDenied, await client.getPermissionState(.microphone) == .needsRequest {
            if await system.requestAccess(.microphone) == .allowed { await retry() }
            return
        }
        failure = error
    }

    private func finish(_ ending: DictationEnding, text: String) {
        lastId = id ?? lastId
        id = nil
        self.ending = ending
        switch ending {
        case .box:
            target?.appendDictation(text)
            phase = .done
        case .send:
            target?.appendDictation(text)
            target?.send()
            phase = .done
        case .empty: phase = .empty
        case .failed: phase = .failed
        case .cancelled: break
        }
        target = nil
        hold(Self.hold(ending))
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
    }

    private func receive(_ event: AppEvent) {
        switch event {
        case .dictationStateChanged(let id, let state, let startedAt):
            guard isCurrent(id) else { return }
            switch state {
            case .starting: phase = .starting
            case .recording:
                phase = .recording
                self.startedAt = startedAt
            case .transcribing: phase = .transcribing
            }
        case .dictationBandsMeasured(let id, let bands):
            if isCurrent(id) { self.bands = bands }
        case .dictationTextChanged(let id, let committed, let tentative):
            guard isCurrent(id) else { return }
            self.committed = committed
            self.tentative = tentative
        case .dictationLiveLost(let id):
            if isCurrent(id) { liveLost = true }
        case .dictationEnded(let id, let ending, let text):
            if isCurrent(id) { finish(ending, text: text) }
        default:
            break
        }
    }

    /// The event is about the dictation on screen. Its first events can arrive before `startDictation` answers, and
    /// name it.
    private func isCurrent(_ eventId: String) -> Bool {
        guard isCapturing else { return false }
        if id == nil, awaitingStart, !cancelledEarly, eventId != lastId { id = eventId }
        return id == eventId
    }
}
