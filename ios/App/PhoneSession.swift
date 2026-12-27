import BackendClients
import Client
import Features
import Foundation
import Observation
import UIKit

/// Which Mac this iPhone is paired with, and the connection to it.
@Observable @MainActor
final class PhoneSession {
    enum State {
        case starting
        case unpaired
        case paired(PhoneViewModel)
    }

    private(set) var state = State.starting
    private(set) var isPairing = false
    private(set) var failure: String?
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
    private var pairing: PairingStore.Pairing?
    private var access = NetworkAccess.local

    /// The computer's files, copied here to show them; the system may clear them.
    private static let files = URL.cachesDirectory.appending(path: "computer", directoryHint: .isDirectory)

    /// What shows while the Mac can't be reached.
    private static let saved = URL.applicationSupportDirectory.appending(path: "saved", directoryHint: .isDirectory)

    /// This iPhone's speech models, and its dictations until the Mac has them.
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
            guard let pairing = try store.read() else { return state = .unpaired }
            try await connect(pairing)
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

    /// Pairs with the Mac whose code was scanned or opened.
    func pair(link: String) async {
        guard !isPairing else { return }
        isPairing = true
        failure = nil
        defer { isPairing = false }
        do {
            let key = try DevicePairing.makeDeviceKey()
            let computer = try await DevicePairing.pair(
                link: link, scheme: scheme, deviceKey: key, deviceName: UIDevice.current.name)
            let pairing = PairingStore.Pairing(deviceKey: key, computer: computer)
            await leaveComputer()
            try store.save(pairing)
            try await connect(pairing)
        } catch {
            show(error)
        }
    }

    func unpair() async {
        if let pairing { AIConsent.forget(computer: pairing.computer.key) }
        store.remove()
        failure = nil
        await leaveComputer()
        state = .unpaired
    }

    /// Lets go of the Mac paired until now, and of everything kept from it.
    private func leaveComputer() async {
        let left = client
        client = nil
        phone?.voice.stopListening()
        speech.startThroughComputer = nil
        speech.tellKeyboard([])
        pairing = nil
        await left?.eraseSaved()
        // Without a client too: a pairing that couldn't be read leaves its copies behind.
        for folder in [Self.saved, Self.files] { try? FileManager.default.removeItem(at: folder) }
    }

    private var phone: PhoneViewModel? {
        if case .paired(let phone) = state { phone } else { nil }
    }

    private func use(_ access: NetworkAccess) {
        self.access = access
        // The sample needs no network.
        if client != nil { phone?.follow(access) }
        // Off the screen the connection rests; coming back wakes it.
        if access != .none, !isOffScreen { wake() }
    }

    private var isOffScreen: Bool { UIApplication.shared.applicationState == .background }

    /// The app came back or the network changed.
    func wake() {
        client?.wake()
        Task { await learnReach() }
    }

    /// Keeps where the Mac can be reached now, so the iPhone finds it when either has moved.
    private func learnReach() async {
        await client?.learnCapabilities()
        phone?.voice.refreshCapabilities()
        // An older Mac can't say: what is kept stays.
        guard let client, let reach = try? await client.refreshReach() else { return }
        // Unpaired or paired again while it answered.
        guard client === self.client, var pairing else { return }
        pairing.computer.addresses = reach.addresses
        pairing.computer.worksAway = reach.worksAway
        pairing.computer.lastConnected = .now
        phone?.follow(pairing.computer)
        // One that can't be saved is learned again on the next connection.
        guard (try? store.save(pairing)) != nil else { return }
        self.pairing = pairing
    }

    /// Learns them on every connection, for as long as the client is held.
    private func followConnection(of client: RemoteClient) {
        let states = client.connectionStates()
        Task { [weak self] in
            for await state in states where state == .connected { await self?.learnReach() }
        }
    }

    private func connect(_ pairing: PairingStore.Pairing) async throws {
        let client = try await RemoteClient.connect(
            to: pairing.computer, deviceKey: pairing.deviceKey, files: Self.files, saved: Self.saved,
            speech: try? await opening?.value, audio: audio)
        self.client = client
        self.pairing = pairing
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
            permissions: system, connectionStates: { client.connectionStates() }, reconnect: { client.wake() },
            unpair: { [weak self] in Task { await self?.unpair() } }, consent: consent)
        phone.follow(access)
        state = .paired(phone)
    }

    /// A pairing already in use stays: a code that failed changes nothing.
    private func show(_ error: any Error) {
        failure = (error as? ClientError)?.text ?? error.localizedDescription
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
                permissions: system, connectionStates: { AsyncStream { $0.yield(.connected) } }, reconnect: {},
                unpair: leave, leaveSample: leave))
    }

    private func leaveSample() {
        phone?.voice.stopListening()
        sampleSpeech?.model.close()
        sampleSpeech?.following.cancel()
        sampleSpeech = nil
        state = .unpaired
    }

    private static let sampleComputer = PairedComputer(name: "Studio Mac", key: "", addresses: [])

    #if DEBUG
        /// `--mock`: the same without its line, as pictures and tests want it.
        private func openTestSample() {
            let isAway = ProcessInfo.processInfo.arguments.contains("--mock-away")
            let asks = ProcessInfo.processInfo.arguments.contains("--mock-consent")
            AIConsent.forget(computer: Self.sampleComputer.key)
            let client = MockClient.demo()
            if isAway {
                client.update { $0.failures["search"] = ClientError(code: .computerUnreachable, detail: "sample") }
            }
            state = .paired(
                PhoneViewModel(
                    client: client, computer: Self.sampleComputer, appName: appName, speech: speech,
                    permissions: system,
                    connectionStates: { AsyncStream { $0.yield(isAway ? .unreachable : .connected) } },
                    reconnect: {}, unpair: {}, consent: asks ? AIConsent(computer: Self.sampleComputer.key) : nil))
        }
    #endif
}
