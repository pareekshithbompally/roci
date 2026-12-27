#if os(iOS)
    import Client
    import Foundation
    import Observation
    import UI

    /// Dictating on the iPhone, one at a time: from Roci, its keyboard or iOS's own buttons, with or without the Mac.
    @Observable @MainActor
    public final class PhoneSpeechViewModel {
        /// Who asked for a dictation, so where its words go.
        public enum Origin: Sendable, Hashable {
            /// Roci's own mic: its words stay on screen to copy.
            case app
            /// The keyboard: its words go to `job`, one press of its key.
            case keyboard(job: String)
            /// The Action Button, Control Center, Siri or Shortcuts: its words are copied and handed back.
            case system
        }

        /// The dictation on screen, from the press to the end of its words.
        struct Take: Identifiable {
            let id = UUID()
            let origin: Origin
            var dictation: String?
            var phase = VoicePill.Phase.starting
            var since = Date.now
            var committed = ""
            var tentative = ""
            /// All of its words, once they are in.
            var text: String?
            var failure: String?
            /// What has happened to the live words; nil while all is well.
            var liveNotice: String?
            /// Done was pressed before the dictation had its id.
            var endsAtOnce = false

            var isRunning: Bool { phase == .starting || phase == .recording || phase == .transcribing }
        }

        private(set) var take: Take?
        /// Each voice band's newest loudness, for the line to read as it draws: never observed.
        @ObservationIgnored let levels = HorizonLevels()
        private(set) var models: [PhoneSpeechModel] = []
        /// How far each download is; nil until its size is known.
        private(set) var downloads: [String: Double?] = [:]
        /// Every dictation its Mac hasn't got yet.
        private var kept: [WaitingDictation] = []
        /// The public keys of the Mac open now and of all that are paired.
        private var computers = (opened: String?.none, paired: Set<String>())
        private(set) var micMinutes: MicMinutes?
        /// When the microphone kept open for the keyboard closes; nil while it is closed.
        private(set) var micEndsAt: Date?
        private(set) var microphone = PhonePermission.notAsked
        private(set) var isKeyboardAdded = false
        private(set) var hasFullAccess = false
        var showsSetup = false
        /// What went wrong outside a dictation.
        var failure: String?

        /// The app will go on running off the screen, for the microphone.
        public var onRunInBackground: () -> Void = {}
        /// Starts a dictation of Roci's own that the paired Mac writes, or this iPhone when the Mac can't. It returns nil
        /// when this iPhone should write instead; itself nil while unpaired.
        public var startThroughComputer: (@Sendable () async throws -> DictationStart?)?

        private let opening: Task<any PhoneSpeech, any Error>
        let system: any PhoneSpeechSystem
        let link: KeyboardLink?
        private var speech: (any PhoneSpeech)?
        /// Its events from the moment it opened, so none of a dictation started at once is missed.
        private var events: AsyncStream<AppEvent>?
        /// What the keyboard was told last.
        private var keyboardStatus = KeyboardLink.Status()
        /// The words the keyboard was told last.
        private var toldHeard: KeyboardLink.Heard?
        /// The voice's levels on their way to the keyboard.
        private var relaying: Task<Void, Never>?
        /// Shortcuts waiting for the words.
        private var asking: [CheckedContinuation<String, Never>] = []
        /// iOS's own buttons waiting to know that the microphone is open.
        private var beginning: [CheckedContinuation<Void, any Error>] = []
        /// The keyboard's job that opened Roci by link.
        private var linkedJob: String?
        /// How many times the models were read.
        private var reloads = 0
        /// Downloads iOS may have cut off while Roci was off the screen: each is taken up again once.
        private var cutOff: Set<String> = []

        /// `open`: this device's speech, which may take a moment; `link`: the keyboard's, nil where there is none.
        public init(
            system: any PhoneSpeechSystem, link: KeyboardLink?,
            open: @escaping @Sendable () async throws -> any PhoneSpeech
        ) {
            self.system = system
            self.link = link
            opening = Task { try await open() }
        }

        // MARK: Following

        /// Follows this device's speech and the keyboard, for as long as the app runs.
        public func follow() async {
            refreshSetup()
            system.show(nil)
            // iOS may have ended Roci in the middle of a dictation.
            dropHeard()
            tellKeyboard()
            guard let speech = await getSpeech(), let events else { return }
            await reload()
            micMinutes = try? await speech.getMicMinutes()
            await withDiscardingTaskGroup { group in
                group.addTask { for await event in events { await self.apply(event) } }
                group.addTask { for await end in speech.micSessionEnds() { await self.applyMicEnd(end) } }
                group.addTask { await self.followRequests() }
                group.addTask { await self.followFullAccess() }
            }
        }

        private func followRequests() async {
            guard let link else { return }
            for await _ in link.requests() { if let request = link.takeRequest() { await answer(request) } }
        }

        private func followFullAccess() async {
            guard let link else { return }
            for await _ in link.fullAccessChanges() { refreshSetup() }
        }

        /// The voice's levels, while the line that draws them shows.
        func followLevels() async {
            guard let speech = await getSpeech() else { return }
            for await frame in speech.dictationLevels() where frame.id == take?.dictation {
                levels.bands = [frame.low, frame.middle, frame.high]
            }
        }

        /// This device's speech, open; opened by iOS off the screen, it starts off the GPU.
        private func getSpeech() async -> (any PhoneSpeech)? {
            if let speech { return speech }
            do {
                let opened = try await opening.value
                if speech == nil {
                    (speech, events) = (opened, opened.events())
                    if !system.isInFront {
                        await opened.leaveFront()
                        if system.isInFront { opened.returnToFront() }
                    }
                }
            } catch {
                failure = Self.describe(error)
            }
            return speech
        }

        private func reload() async {
            guard let speech else { return }
            reloads += 1
            let mine = reloads
            do {
                let listed = try await speech.listModels()
                // One begun later knows more.
                guard mine == reloads else { return }
                models = listed
                link?.tellAppleLanguage(keyboardLanguage)
                kept = try await speech.listWaitingDictations()
            } catch {
                failure = Self.describe(error)
            }
        }

        private func apply(_ event: AppEvent) async {
            switch event {
            case .dictationStateChanged(let id, let state, let changedAt): enter(state, id: id, at: changedAt)
            case .dictationTextChanged(let id, let committed, let tentative):
                change(id) { ($0.committed, $0.tentative) = (committed, tentative) }
                if let take { tellHeard(take.committed, take.tentative) }
            // No more come live. What the keyboard shows would stand still; Roci's own sheet keeps it.
            case .dictationLiveLost(let id):
                change(id) { $0.liveNotice = $0.liveNotice ?? VoiceCopy.liveLost }
                if take?.dictation == id { tellHeard("", "") }
            case .dictationTakenOver(let id, let isMidway):
                change(id) { $0.liveNotice = VoiceCopy.takenOver(isMidway: isMidway) }
            case .dictationEnded(let id, let ending, let failure, let text):
                if take?.dictation == id { settle(ending, failure: failure, text: text) }
            case .modelDownloadProgressed(let id, let done, let total):
                downloads[id] = .some(total > 0 ? Double(done) / Double(total) : nil)
            case .modelDownloadFinished(let id, let error, let cancelled):
                await finishDownload(id, error: cancelled ? nil : error)
            case .dictationSaved, .dictationDeleted: await reload()
            case .lagged: await catchUp()
            default: break
            }
        }

        /// The event stream fell behind: what runs now is asked for.
        private func catchUp() async {
            await reload()
            guard let running = take?.dictation else { return }
            if let now = speech?.getDictationState(), now.id == running {
                enter(now.state, id: now.id, at: now.changedAt)
            } else if take?.isRunning == true {
                settle(.failed, failure: nil, text: "")
            }
        }

        /// The dictation's sheet shows. A keyboard's has one only when it opened Roci: in Roci, its words go in under it.
        var showsTake: Bool {
            guard let take else { return false }
            if case .keyboard(let job) = take.origin { return job == linkedJob && !showsSetup }
            return true
        }

        // MARK: Dictating

        /// Dictates in Roci, or shows what must be set up first.
        public func dictate() {
            if isReadyToDictate() { Task { await start(.app) } }
        }

        public func start(_ origin: Origin) async {
            guard take?.isRunning != true else { return }
            let mine = Take(origin: origin)
            take = mine
            levels.bands = []
            keyboardStatus.job = nil
            link?.dropWords()
            dropHeard()
            system.beginWork()
            if !system.isInFront { onRunInBackground() }
            announce()
            guard await allowMicrophone() else { return refuse(mine, Self.noMicrophone) }
            guard let speech = await getSpeech() else {
                defer { failure = nil }
                return refuse(mine, failure ?? "")
            }
            if models.isEmpty { await reload() }
            guard chosenModel != nil else { return refuse(mine, Self.noModel) }
            guard take?.id == mine.id else { return }
            do {
                if case .keyboard = origin { try await speech.startMicSession() }
                guard case .started(let id) = try await begin(origin, with: speech) else {
                    return refuse(mine, Self.noMicrophone)
                }
                // Cancelled meanwhile, or another began.
                guard take?.id == mine.id else { return speech.cancelDictation(id: id) }
                take?.dictation = id
                if take?.endsAtOnce == true { speech.stopDictation(id: id) }
            } catch {
                refuse(mine, Self.describe(error))
            }
        }

        /// In Roci the Mac writes; the keyboard's and iOS's own buttons' are this iPhone's.
        private func begin(_ origin: Origin, with speech: any PhoneSpeech) async throws -> DictationStart {
            if origin == .app, let started = try await startThroughComputer?() { return started }
            return try await speech.startDictation()
        }

        /// Done: the words are finished, then go where the dictation came from.
        func finish() {
            guard take?.isRunning == true else { return }
            if let id = take?.dictation { speech?.stopDictation(id: id) } else { take?.endsAtOnce = true }
        }

        func cancel() {
            guard let take, take.isRunning else { return }
            if let id = take.dictation { speech?.cancelDictation(id: id) }
            settle(.cancelled, failure: nil, text: "")
        }

        /// The dictation's sheet was closed.
        public func close() {
            cancel()
            take = nil
        }

        /// iOS's own buttons: starts a dictation, or ends the one running and returns its words.
        public func toggle() async throws -> String {
            guard take?.isRunning == true else {
                // iOS keeps the app running for the button only until this returns.
                try await withCheckedThrowingContinuation { (begun: CheckedContinuation<Void, any Error>) in
                    beginning.append(begun)
                    Task { await start(.system) }
                }
                return ""
            }
            return await withCheckedContinuation { words in
                asking.append(words)
                finish()
            }
        }

        /// The keyboard opened Roci with a link: its job starts here, and the user goes back to it.
        public func open(_ link: URL) async -> Bool {
            guard let job = KeyboardLink.readJob(from: link) else { return false }
            linkedJob = job
            await answer(.init(.start, job: job))
            return true
        }

        private func answer(_ request: KeyboardLink.Request) async {
            let origin = Origin.keyboard(job: request.job)
            switch request.act {
            // One press can come twice: as a request, then as the link.
            case .start: if keyboardStatus.job != request.job { await start(origin) }
            case .finish: if take?.origin == origin { finish() }
            case .cancel: if take?.origin == origin { cancel() }
            }
            // An answer even when nothing changed: the keyboard is waiting for one.
            tellKeyboard()
        }

        private func allowMicrophone() async -> Bool {
            if system.microphone == .notAsked, system.isInFront { _ = await system.askForMicrophone() }
            refreshSetup()
            return microphone == .allowed
        }

        private func change(_ id: String, _ edit: (inout Take) -> Void) {
            guard var now = take, now.dictation == id else { return }
            edit(&now)
            take = now
        }

        private func enter(_ state: DictationState, id: String, at: Date) {
            // Its first events may come before `startDictation` has answered.
            if take?.isRunning == true, take?.dictation == nil, state == .starting { take?.dictation = id }
            change(id) {
                switch state {
                case .starting: $0.phase = .starting
                case .recording: ($0.phase, $0.since) = (.recording, at)
                case .transcribing: $0.phase = .transcribing
                }
            }
            announce()
            if state == .recording { relayLevels() }
            if state != .starting { answerButtons(.success(())) }
        }

        private func answerButtons(_ answer: Result<Void, any Error>) {
            for begun in beginning { begun.resume(with: answer) }
            beginning = []
        }

        /// A dictation that couldn't start.
        private func refuse(_ refused: Take, _ reason: String) {
            guard take?.id == refused.id else { return }
            settle(.failed, failure: nil, text: "", reason: reason)
        }

        private func settle(_ ending: DictationEnding, failure: DictationFailure?, text: String, reason: String? = nil)
        {
            guard let ended = take, ended.isRunning else { return }
            switch ending {
            case .box, .send:
                take?.phase = .done
                take?.text = text
                deliver(text, to: ended.origin)
            case .empty: take?.phase = .empty
            case .failed:
                take?.phase = .failed
                take?.failure = reason ?? VoiceCopy.failed(failure)
            case .cancelled: take?.phase = .done
            }
            relaying?.cancel()
            relaying = nil
            dropHeard()
            announce()
            for words in asking { words.resume(returning: take?.text ?? "") }
            asking = []
            answerButtons(take?.failure.map { .failure(DictationRefusal(reason: $0)) } ?? .success(()))
            system.endWork()
            // Only Roci's own words, and what went wrong in front of the user, stay on screen.
            let staysOpen = ending != .cancelled && (ended.origin == .app || ending == .failed && system.isInFront)
            if !staysOpen { take = nil }
            // Nothing to hear with: setup says what is missing.
            let lacksSetup = speech != nil && (chosenModel == nil || microphone != .allowed)
            if ending == .failed, lacksSetup, system.isInFront { (take, showsSetup) = (nil, true) }
        }

        private func deliver(_ text: String, to origin: Origin) {
            switch origin {
            case .app: break
            case .keyboard(let job): link?.leaveWords(text, job: job)
            case .system: system.copy(text)
            }
        }

        // MARK: What others are told

        /// Tells the keyboard, the Lock Screen and the Dynamic Island how things stand.
        private func announce() {
            if let take, case .keyboard(let job) = take.origin {
                keyboardStatus.job = job
                keyboardStatus.stage = take.stage
                keyboardStatus.since = take.since
            }
            tellKeyboard()
            system.show(activity)
        }

        private func tellKeyboard() {
            keyboardStatus.micOpenUntil = micEndsAt
            link?.publish(keyboardStatus)
        }

        /// The keyboard shows the words as they come.
        private func tellHeard(_ committed: String, _ tentative: String) {
            guard let take, case .keyboard(let job) = take.origin else { return }
            let now = KeyboardLink.Heard(job: job, committed: committed, tentative: tentative)
            // Every slice of sound is answered with all of the words, changed or not.
            guard now != toldHeard else { return }
            toldHeard = now
            link?.tell(now)
        }

        private func dropHeard() {
            toldHeard = nil
            link?.dropHeard()
        }

        /// The keyboard's line moves with the voice for as long as its dictation runs.
        private func relayLevels() {
            guard relaying == nil, let link, let speech, let take, case .keyboard = take.origin else { return }
            let meter = link.makeVoiceMeter()
            relaying = Task {
                for await frame in speech.dictationLevels() where frame.id == take.dictation {
                    meter.send([frame.low, frame.middle, frame.high])
                }
            }
        }

        private var activity: PhoneSpeechActivity? {
            if let take, take.isRunning {
                let stage: PhoneSpeechActivity.Stage =
                    switch take.phase {
                    case .starting: .starting
                    case .transcribing: .transcribing
                    default: .listening
                    }
                return .init(stage: stage, at: take.since)
            }
            return micEndsAt.map { .init(stage: .micOpen, at: $0) }
        }

        // MARK: The microphone kept open

        private func applyMicEnd(_ end: Date?) {
            guard end != micEndsAt else { return }
            micEndsAt = end
            announce()
        }

        public func closeMicrophone() {
            speech?.endMicSession()
        }

        func setMicMinutes(_ minutes: Int) async {
            await run { try await $0.setMicMinutes(minutes) }
            micMinutes = try? await speech?.getMicMinutes()
        }

        // MARK: Models

        /// The model that can write a dictation now: here, chosen, and told the languages it needs.
        var chosenModel: PhoneSpeechModel? {
            models.first { $0.isChosen && $0.state == .ready && $0.isTold }
        }

        /// What the keyboard writes by itself; Apple's model needn't be here yet, as the keyboard gets it too.
        private var keyboardLanguage: String? {
            models.first { $0.isChosen && $0.isBuiltIn && $0.isTold }?.builtInLanguage
        }

        func choose(_ model: PhoneSpeechModel) async { await run { try await $0.chooseModel(id: model.id) } }

        func setSpoken(_ language: PhoneSpeechModel.Language, _ isSpoken: Bool) async {
            await run { try await $0.setLanguageSpoken(code: language.code, isSpoken: isSpoken) }
            // Apple's model is a download for each language.
            let apple = models.first { $0.isBuiltIn && $0.isChosen && $0.isTold }
            if let apple, apple.state == .missing { await download(apple.id) }
        }

        /// A dictation is being heard or written.
        public var isDictating: Bool { take?.isRunning == true }

        /// Without a model there is nothing to hear with: setup comes first.
        func isReadyToDictate() -> Bool {
            if chosenModel == nil { showsSetup = true }
            return chosenModel != nil
        }

        func setScript(_ script: SpeechScript) async { await run { try await $0.setScript(script) } }

        /// The keyboard spells the user's own words as the Mac does.
        public func tellKeyboard(_ vocabulary: [VocabularyTerm]) { link?.tell(Respelling(vocabulary)) }

        func download(_ id: String) async {
            downloads[id] = .some(nil)
            await run { try await $0.startModelDownload(id: id) }
            if !models.contains(where: { $0.id == id && $0.state == .downloading }) { downloads[id] = nil }
        }

        func cancelDownload(_ id: String) async {
            cutOff.remove(id)
            await run { try $0.cancelModelDownload(id: id) }
        }

        func delete(_ model: PhoneSpeechModel) async { await run { try await $0.deleteModel(id: model.id) } }

        private func finishDownload(_ id: String, error: String?) async {
            downloads[id] = nil
            if error == nil {
                cutOff.remove(id)
            } else if cutOff.contains(id) {
                if system.isInFront { return await resumeDownload(id) }
            } else {
                failure = error
            }
            await reload()
        }

        private func resumeDownload(_ id: String) async {
            cutOff.remove(id)
            await download(id)
        }

        // MARK: Waiting for the Mac

        /// What the open Mac hasn't got yet.
        var waiting: [Dictation] {
            kept.filter { $0.computer == nil || $0.computer == computers.opened }.map(\.dictation)
        }

        /// What was said for a Mac that is no longer paired: it goes to no other.
        var orphaned: [Dictation] {
            kept.filter { $0.computer.map { !computers.paired.contains($0) } ?? false }.map(\.dictation)
        }

        /// Another Mac's turn, or none's.
        public func follow(opened: String?, paired: Set<String>) async {
            computers = (opened, paired)
            await reload()
        }

        func deleteWaiting(_ dictation: Dictation) async {
            await run { try await $0.deleteWaitingDictation(id: dictation.id) }
        }

        /// Does `work`, says what went wrong, and reads how things stand after it.
        private func run(_ work: (any PhoneSpeech) async throws -> Void) async {
            guard let speech = await getSpeech() else { return }
            do { try await work(speech) } catch { failure = Self.describe(error) }
            await reload()
        }

        // MARK: Setup

        var isSetUp: Bool { chosenModel != nil && microphone == .allowed && isKeyboardAdded && hasFullAccess }

        func askForMicrophone() async {
            _ = await system.askForMicrophone()
            refreshSetup()
        }

        private func refreshSetup() {
            microphone = system.microphone
            isKeyboardAdded = system.isKeyboardAdded
            hasFullAccess = link?.hasFullAccess ?? false
        }

        // MARK: The app's place

        public func leaveFront() async {
            cutOff.formUnion(downloads.keys)
            // The Mac may be writing Roci's own: that one keeps its connection.
            let isOwn = take?.isRunning == true && take?.origin == .app
            if !isOwn, take?.isRunning == true || micEndsAt != nil { onRunInBackground() }
            guard let speech else { return }
            system.beginWork()
            await speech.leaveFront()
            system.endWork()
            // Back before that was done.
            if system.isInFront { speech.returnToFront() }
        }

        public func returnToFront() {
            speech?.returnToFront()
            refreshSetup()
            for id in cutOff where downloads[id] == nil { Task { await resumeDownload(id) } }
        }

        private static let noMicrophone = String(localized: "Allow the microphone in Settings to dictate.")
        private static let noModel = String(localized: "Finish setting up dictation in Settings › Dictation.")
        private static func describe(_ error: any Error) -> String {
            (error as? ClientError)?.text ?? error.localizedDescription
        }
    }

    /// Why a dictation asked for by iOS's own buttons didn't start, in words iOS shows.
    private struct DictationRefusal: Error, CustomLocalizedStringResourceConvertible {
        let reason: String
        var localizedStringResource: LocalizedStringResource { "\(reason)" }
    }

    extension PhoneSpeechViewModel.Take {
        /// How the keyboard is told of it.
        fileprivate var stage: KeyboardLink.Status.Stage {
            switch phase {
            case .starting: .starting
            case .recording: .recording
            case .transcribing: .transcribing
            case .done: .done
            case .empty: .empty
            case .failed: .failed
            }
        }
    }
#endif
