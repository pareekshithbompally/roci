import BackendClients
import Client
import Features
import Foundation
import Observation
import UIKit

/// The Macs this iPhone is paired with, whose turn it is, and the connection to that one (ADR 0049).
@Observable @MainActor
final class PhoneSession {
    enum State {
        case starting
        case unpaired
        case paired(PhoneViewModel)
    }

    private(set) var state = State.starting
    let computers = ComputersViewModel()
    let appName = Bundle.main.string("CFBundleDisplayName")
    private let scheme = Bundle.main.string("AppURLScheme")
    /// Dictating on this iPhone, paired or not.
    let speech: PhoneSpeechViewModel
    /// The sample's own dictating while it is open, made up as the rest of it.
    private var sampleSpeech: (model: PhoneSpeechViewModel, following: Task<Void, Never>)?
    /// The dictating on the screen.
    var shownSpeech: PhoneSpeechViewModel { sampleSpeech?.model ?? speech }
    private let system: SpeechSystem
    /// The microphone and speaker of a conversation with the Mac.
    private let audio = VoiceProcessingAudio()
    private let opening: Task<DevicePhoneSpeech, any Error>?
    private let store = PairingStore()
    private let network = NetworkChanges()
    private var client: RemoteClient?
    /// What follows that connection, for as long as it is this Mac's turn.
    private var following: Task<Void, Never>?
    /// Every Mac paired, and the one that is open.
    private var pairings: [PairingStore.Pairing] = []
    private var pairing: PairingStore.Pairing?
    /// Another Mac's turn is on its way: one change at a time.
    private var isChanging = false
    private var access = NetworkAccess.local

    /// This iPhone's speech models, and its dictations until their Mac has them.
    private static let speechFolder = URL.applicationSupportDirectory.appending(
        path: "speech", directoryHint: .isDirectory)

    init() {
        let system = SpeechSystem(keyboard: Bundle.main.string("KeyboardIdentifier"))
        self.system = system
        let link = KeyboardLink(group: Bundle.main.string("AppGroup"))
        if Self.isSample {
            opening = nil
            speech = PhoneSpeechViewModel(system: system, link: nil) { MockPhoneSpeech() }
        } else {
            let resources = Bundle.main.resourceURL ?? Bundle.main.bundleURL
            let apple = AnalyzerSpeechRecognizer(appName: Bundle.main.string("AppName"))
            let opening = Task {
                try await DevicePhoneSpeech.open(folder: Self.speechFolder, resources: resources, apple: apple)
            }
            self.opening = opening
            speech = PhoneSpeechViewModel(system: system, link: link) { try await opening.value }
        }
        speech.onRunInBackground = { [weak self] in
            // What the Mac hears of a conversation or a dictation needs the connection.
            if self?.phone?.voice.isListening != true { self?.client?.rest() }
        }
        computers.onPair = { [weak self] link in Task { await self?.pair(link: link) } }
        computers.onOpen = { [weak self] computer in Task { await self?.switchTo(computer) } }
        computers.onRemove = { [weak self] in Task { await self?.remove() } }
        Task { [speech] in await speech.follow() }
    }

    private static var isSample: Bool {
        #if DEBUG
            return ProcessInfo.processInfo.arguments.contains("--mock")
        #else
            return false
        #endif
    }

    func start() async {
        guard case .starting = state else { return }
        #if DEBUG
            if Self.isSample { return openTestSample() }
        #endif
        network.onChange { [weak self] in self?.use($0) }
        do {
            pairings = try store.list()
            let last = lastOpened
            ComputerFolders.adoptFirst(for: last?.computer.key)
            ComputerFolders.eraseAll(except: Set(pairings.map(\.computer.key)))
            guard let last else { return state = .unpaired }
            try await connect(last)
        } catch {
            show(error)
        }
    }

    /// A link opened Roci: its keyboard's, or a Mac's pairing code.
    func open(_ link: URL) async {
        if sampleSpeech != nil { leaveSample() }
        if await speech.open(link) { return }
        await pair(link: link.absoluteString)
    }

    func returnToFront() {
        speech.returnToFront()
        wake()
    }

    func leaveFront() {
        Task { await speech.leaveFront() }
    }

    // MARK: Whose turn it is

    /// Pairs with the Mac whose code was scanned or opened, and opens it. One already paired keeps its key and its place.
    private func pair(link: String) async {
        await change {
            computers.isPairing = true
            defer { computers.isPairing = false }
            let key = try DevicePairing.readComputerKey(link: link, scheme: scheme)
            let known = pairings.first { $0.computer.key == key }
            let deviceKey = try known?.deviceKey ?? DevicePairing.makeDeviceKey()
            let computer = try await DevicePairing.pair(
                link: link, scheme: scheme, deviceKey: deviceKey, deviceName: UIDevice.current.name)
            let pairing = PairingStore.Pairing(deviceKey: deviceKey, computer: computer)
            // The Mac lists this iPhone now, whatever comes of opening it.
            try keep(pairing)
            try await open(pairing)
        }
    }

    private func switchTo(_ computer: PairedComputer) async {
        await change {
            guard let next = pairings.first(where: { $0.computer.key == computer.key }) else { return }
            let before = phone
            try await open(next)
            phone?.open(after: before)
        }
    }

    /// Forgets the open Mac and everything kept from it, then opens the one used last.
    private func remove() async {
        await change {
            guard let removed = pairing else { return }
            let key = removed.computer.key
            try await leave()
            do {
                try store.remove(key)
            } catch {
                try? await connect(removed)
                throw error
            }
            AIConsent.forget(computer: key)
            ComputerFolders(computer: key).erase()
            pairings.removeAll { $0.computer.key == key }
            if let next = lastOpened { return try await connect(next) }
            await tellPaired(opened: nil)
            state = .unpaired
        }
    }

    /// The Mac open when the app last ran, else the one connected to last.
    private var lastOpened: PairingStore.Pairing? {
        pairings.first { $0.computer.key == store.opened }
            ?? pairings.max {
                ($0.computer.lastConnected ?? .distantPast) < ($1.computer.lastConnected ?? .distantPast)
            }
    }

    /// Does `work` alone, or says why it couldn't be done.
    private func change(_ work: () async throws -> Void) async {
        guard !isChanging else { return }
        isChanging = true
        computers.failure = nil
        defer { isChanging = false }
        do {
            try checkQuiet()
            try await work()
        } catch {
            show(error)
        }
    }

    /// What is being said belongs to the open Mac, so its turn doesn't end under it.
    private func checkQuiet() throws {
        if speech.isDictating || phone?.voice.isListening == true { throw StillListening() }
    }

    private struct StillListening: LocalizedError {
        var errorDescription: String? { ComputersViewModel.finishFirst }
    }

    /// Opens `next` in place of the Mac open now, which opens again when `next` can't be.
    private func open(_ next: PairingStore.Pairing) async throws {
        let before = pairing
        try await leave()
        do {
            try await connect(next)
        } catch {
            if let before { try? await connect(before) }
            throw error
        }
    }

    /// Ends the open Mac's turn, before anything of another's begins.
    private func leave() async throws {
        // Without this iPhone's dictations, those for the Mac being left can't be marked as its own.
        if client != nil { _ = try await opening?.value }
        try checkQuiet()
        speech.startThroughComputer = nil
        phone?.endTurn()
        guard let left = client, let pairing else { return }
        client = nil
        following?.cancel()
        do {
            try await left.leave()
        } catch {
            try? await connect(pairing)
            throw error
        }
        self.pairing = nil
        speech.tellKeyboard([])
    }

    /// Keeps `pairing`, new or changed.
    private func keep(_ pairing: PairingStore.Pairing) throws {
        try store.save(pairing)
        if let index = pairings.firstIndex(where: { $0.computer.key == pairing.computer.key }) {
            pairings[index] = pairing
        } else {
            pairings.append(pairing)
        }
        computers.show(pairings.map(\.computer), opened: self.pairing?.computer.key)
    }

    /// Tells the screens and the waiting dictations which Macs there are, and which is open.
    private func tellPaired(opened: String?) async {
        computers.show(pairings.map(\.computer), opened: opened)
        await speech.follow(opened: opened, paired: Set(pairings.map(\.computer.key)))
    }

    private var phone: PhoneViewModel? {
        if case .paired(let phone) = state { phone } else { nil }
    }

    private func use(_ access: NetworkAccess) {
        self.access = access
        // Off the screen the connection rests; coming back wakes it.
        if access != .none, !isOffScreen { wake() } else { tellNetwork() }
    }

    private var isOffScreen: Bool { UIApplication.shared.applicationState == .background }

    /// The sample needs no network.
    private func tellNetwork() {
        guard client != nil else { return }
        phone?.follow(access, isOnTailscale: NetworkInterface.listRunning().contains(where: \.isTailscale))
    }

    /// The app came back or the network changed.
    func wake() {
        client?.wake()
        tellNetwork()
        Task { await learnReach() }
    }

    /// Keeps where the Mac can be reached now, so the iPhone finds it when either has moved.
    private func learnReach() async {
        await client?.learnCapabilities()
        phone?.voice.refreshCapabilities()
        // An older Mac can't say: what is kept stays.
        guard let client, let reach = try? await client.refreshReach() else { return }
        // Another Mac's turn came while it answered.
        guard client === self.client, var pairing else { return }
        pairing.computer.addresses = reach.addresses
        pairing.computer.worksAway = reach.worksAway
        pairing.computer.lastConnected = .now
        phone?.follow(pairing.computer)
        // One that can't be saved is learned again on the next connection.
        guard (try? keep(pairing)) != nil else { return }
        self.pairing = pairing
    }

    /// Learns them on every connection, and when the Mac says its networks changed.
    private func followConnection(of client: RemoteClient) {
        let (states, changes) = (client.connectionStates(), client.changes { $0 == .settingChanged(.pairing) })
        following = Task { [weak self] in
            await withDiscardingTaskGroup { group in
                group.addTask { [weak self] in
                    for await state in states where state == .connected { await self?.learnReach() }
                }
                group.addTask { [weak self] in
                    for await _ in changes { await self?.learnReach() }
                }
            }
        }
    }

    private func connect(_ pairing: PairingStore.Pairing) async throws {
        let folders = ComputerFolders(computer: pairing.computer.key)
        let client = try await RemoteClient.connect(
            to: pairing.computer, deviceKey: pairing.deviceKey, files: folders.files, saved: folders.saved,
            speech: try? await opening?.value, audio: audio)
        self.client = client
        self.pairing = pairing
        store.opened = pairing.computer.key
        await tellPaired(opened: pairing.computer.key)
        if isOffScreen { client.rest() }
        let consent = AIConsent(computer: pairing.computer.key)
        speech.startThroughComputer = {
            // Nothing said goes to the Mac's companies before they are allowed: this iPhone writes it.
            guard await consent.isGiven else { return nil }
            return try await client.startDictation()
        }
        followConnection(of: client)
        let phone = PhoneViewModel(
            client: client, computer: pairing.computer, appName: appName, speech: speech,
            permissions: system, link: client, computers: computers, consent: consent)
        state = .paired(phone)
        tellNetwork()
    }

    /// The Mac in use stays: a code that failed changes nothing.
    private func show(_ error: any Error) {
        let failure = (error as? ClientError)?.text ?? error.localizedDescription
        computers.failure = failure
        phone?.tell(failure)
        if client == nil { state = .unpaired }
    }

    /// The app on made-up data, for someone without a Mac at hand: nothing is sent or kept.
    func openSample() {
        let speech = PhoneSpeechViewModel(system: system, link: nil) { MockPhoneSpeech() }
        sampleSpeech = (speech, Task { await speech.follow() })
        let leave: () -> Void = { [weak self] in self?.leaveSample() }
        state = .paired(
            PhoneViewModel(
                client: MockClient.demo(), computer: Self.sampleComputer, appName: appName, speech: speech,
                permissions: system, link: MockComputerLink(), leaveSample: leave))
    }

    private func leaveSample() {
        phone?.voice.stopListening()
        sampleSpeech?.model.close()
        sampleSpeech?.following.cancel()
        sampleSpeech = nil
        state = .unpaired
    }

    private static let sampleComputer = PairedComputer(
        name: "Studio Mac", key: "sample-studio", addresses: [], worksAway: false)

    #if DEBUG
        /// `--mock`: the same without its line, and with a second Mac, as pictures and tests want it.
        private func openTestSample() {
            let other = PairedComputer(
                name: "MacBook Air", key: "sample-air", addresses: [], lastConnected: .now.addingTimeInterval(-86_400))
            AIConsent.forget(computer: Self.sampleComputer.key)
            openTestSample(Self.sampleComputer, of: [Self.sampleComputer, other])
        }

        private func openTestSample(_ computer: PairedComputer, of paired: [PairedComputer]) {
            let isAway = ProcessInfo.processInfo.arguments.contains("--mock-away")
            let asks = ProcessInfo.processInfo.arguments.contains("--mock-consent")
            let client = MockClient.demo()
            if isAway {
                client.update { $0.failures["search"] = ClientError(code: .computerUnreachable, detail: "sample") }
            }
            computers.show(paired, opened: computer.key)
            computers.onOpen = { [weak self] next in
                let before = self?.phone
                self?.openTestSample(next, of: paired)
                self?.phone?.open(after: before)
            }
            computers.onRemove = { [weak self] in
                let left = paired.filter { $0.key != computer.key }
                guard let next = left.first else {
                    self?.state = .unpaired
                    return
                }
                self?.openTestSample(next, of: left)
            }
            let isOnTailscale = ProcessInfo.processInfo.arguments.contains("--mock-tailscale")
            var shown = computer
            shown.worksAway = isOnTailscale
            let phone = PhoneViewModel(
                client: client, computer: shown, appName: appName, speech: speech, permissions: system,
                link: MockComputerLink(isAway ? .unreachable : .connected, worksAway: isOnTailscale),
                computers: computers, consent: asks ? AIConsent(computer: computer.key) : nil)
            state = .paired(phone)
            phone.follow(.local, isOnTailscale: isOnTailscale)
        }
    #endif
}
