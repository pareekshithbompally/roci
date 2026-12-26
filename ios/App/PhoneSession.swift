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
    let appName = Bundle.main.object(forInfoDictionaryKey: "CFBundleDisplayName") as? String ?? ""
    private let scheme = Bundle.main.object(forInfoDictionaryKey: "AppURLScheme") as? String ?? ""
    private let store = PairingStore()
    private let network = NetworkChanges()
    private var client: RemoteClient?
    private var pairing: PairingStore.Pairing?

    /// The computer's files, copied here to show them; the system may clear them.
    private static let files = URL.cachesDirectory.appending(path: "computer", directoryHint: .isDirectory)

    func start() async {
        guard case .starting = state else { return }
        #if DEBUG
            if ProcessInfo.processInfo.arguments.contains("--mock") { return openSample() }
        #endif
        network.onChange { [weak self] in self?.wake() }
        do {
            guard let pairing = try store.read() else { return state = .unpaired }
            try await connect(pairing)
        } catch {
            show(error)
        }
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
            try store.save(pairing)
            try await connect(pairing)
        } catch {
            show(error)
        }
    }

    func unpair() {
        store.remove()
        client = nil
        pairing = nil
        try? FileManager.default.removeItem(at: Self.files)
        state = .unpaired
    }

    /// The app came back or the network changed.
    func wake() {
        client?.wake()
        Task { await learnReach() }
    }

    /// Keeps where the Mac can be reached now, so the iPhone finds it when either has moved.
    private func learnReach() async {
        // An older Mac can't say: what is kept stays.
        guard let client, let reach = try? await client.refreshReach() else { return }
        // Unpaired or paired again while it answered.
        guard client === self.client, var pairing else { return }
        pairing.computer.addresses = reach.addresses
        pairing.computer.worksAway = reach.worksAway
        guard pairing.computer != self.pairing?.computer else { return }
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
            to: pairing.computer, deviceKey: pairing.deviceKey, files: Self.files)
        self.client = client
        self.pairing = pairing
        followConnection(of: client)
        state = .paired(
            PhoneViewModel(
                client: client, computer: pairing.computer, appName: appName,
                connectionStates: { client.connectionStates() }, reconnect: { client.wake() }))
    }

    /// A pairing already in use stays: a code that failed changes nothing.
    private func show(_ error: any Error) {
        failure = (error as? ClientError)?.text ?? error.localizedDescription
        if client == nil { state = .unpaired }
    }

    #if DEBUG
        private func openSample() {
            let computer = PairedComputer(name: "Studio Mac", key: "", addresses: [])
            state = .paired(
                PhoneViewModel(
                    client: MockClient.demo(), computer: computer, appName: appName,
                    connectionStates: { AsyncStream { $0.yield(.connected) } }, reconnect: {}))
        }
    #endif
}
