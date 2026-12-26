import Client
import Foundation
import Observation

/// Settings › Providers: the rows Rust reads (catalog, saved rows, statuses, checks), changed one field at a time.
@Observable @MainActor
public final class ProvidersViewModel {
    /// Where a provider row leads.
    public enum Route: Hashable, Sendable {
        case provider(String)
        case onDevice
    }

    public private(set) var settings = ProviderSettings()
    /// This device's known ports were scanned: the servers section is complete.
    public private(set) var scanned = false
    public private(set) var rescanning = false
    /// The providers being tested: one that ends leaves the others' tests showing.
    public private(set) var testing: Set<String> = []
    /// Models the open provider lists (Add Model); nil until asked.
    public private(set) var offered: [ProviderModel]?
    public private(set) var offeredFailure: String?
    /// The last failed load or save, shown under the pane's header.
    public let saving = SaveTracker()

    private let client: any BackendClient

    public init(client: any BackendClient) {
        self.client = client
    }

    public var cloud: [ProviderSetting] { settings.providers.filter { $0.kind == .cloud } }

    public func row(_ provider: String) -> ProviderSetting? {
        (settings.providers + settings.servers).first { $0.provider == provider }
    }

    // MARK: Loading

    /// The saved and catalog rows first, then the servers once this device is scanned.
    public func load() async {
        await saving.load { settings = try await client.listProviderSettings(scan: .none) }
        if !scanned { await rescan() }
    }

    /// Scans this device's known ports for servers (Rescan).
    public func rescan() async {
        rescanning = true
        await saving.run(failing: String(localized: "Couldn’t rescan servers")) {
            settings = try await client.listProviderSettings(scan: .thisDevice)
        }
        rescanning = false
        scanned = true
    }

    /// Re-reads the rows without asking anyone; each keeps its last check.
    private func refresh() async {
        await saving.run { settings = try await client.listProviderSettings(scan: .none) }
    }

    // MARK: Changes

    /// Switching on a server that was only found adds it.
    public func setEnabled(_ on: Bool, for provider: String) async {
        if let row = row(provider), row.kind == .server, !row.saved, let address = row.baseUrl {
            if case .failure(let failure) = await addServer(address) { saving.report(failure.sentence) }
        } else {
            await change(.setActive(provider: provider, on: on))
        }
    }

    public func setKey(_ key: String, for provider: String) async {
        guard key != (row(provider)?.apiKey ?? "") else { return }
        await change(.setApiKey(provider: provider, key: key))
    }

    public func setBaseURL(_ url: String, for provider: String) async {
        guard url != (row(provider)?.baseUrl ?? "") else { return }
        await change(.setBaseUrl(provider: provider, url: url))
    }

    public func setServerApp(_ app: String?, for provider: String) async {
        await change(.setServerApp(provider: provider, app: app))
    }

    /// Add Models: the ticked models, in the order given.
    public func addModels(_ ids: [String], to provider: String) async {
        for id in ids { await change(.addModel(provider: provider, model: id)) }
    }

    public func removeModel(_ id: String, from provider: String) async {
        await change(.removeModel(provider: provider, model: id))
    }

    public func rename(_ model: String, of provider: String, to name: String) async {
        await change(.renameModel(provider: provider, model: model, name: name))
    }

    /// Flips one capability of a model (its ⋯ menu): saves the opposite of what Rust says it has now.
    public func toggle(_ toggle: CapabilityToggle, of model: ProviderModel, on provider: String) async {
        let change = ProviderChange.setModelOverride(
            provider: provider, model: model.id, capability: toggle.capability, value: !toggle.on)
        await self.change(change)
    }

    // MARK: Test Connection, Add Model, Add Server

    /// Lists the provider's models: proves the key works and saves the outcome, which the Status row shows.
    public func test(_ provider: String) async {
        guard testing.insert(provider).inserted else { return }
        defer { testing.remove(provider) }
        await finishSaving()
        if let row = row(provider), !ProviderWords.isReady(row) { return saving.report(ProviderWords.missing(row)) }
        if await saving.run({ _ = try await client.testProvider(provider) }) { await refresh() }
    }

    /// A key typed just before is saved first.
    private func finishSaving() async {
        await Task.yield()
        await chain?.value
    }

    /// What Add Model offers: the provider's list, tested first when it never was or last failed.
    public func loadOffered(_ provider: String) async {
        offered = nil
        offeredFailure = nil
        await finishSaving()
        if let row = row(provider), !ProviderWords.isReady(row) {
            offered = []
            offeredFailure = ProviderWords.missing(row)
            return
        }
        if row(provider)?.check?.ok != true { await test(provider) }
        do {
            offered = try await client.listProviderModels(provider)
        } catch let error as ClientError {
            offered = []
            offeredFailure = error.text
        } catch {}
    }

    /// Add Server: saves the server at `address` (it must answer); returns its provider id, or the sentence to show.
    public func addServer(_ address: String) async -> Result<String, AddServerFailure> {
        do {
            switch try await client.addLocalServer(address: address) {
            case .saved(let provider):
                await refresh()
                return .success(provider)
            case .invalid: return .failure(.init(String(localized: "“\(address)” isn’t a valid address.")))
            case .needsHttps:
                return .failure(
                    .init(
                        String(
                            localized:
                                "A server on another computer needs an https:// address, such as the one tailscale serve gives it."
                        )))
            case .noAnswer(let baseUrl):
                return .failure(.init(String(localized: "No OpenAI-compatible server answered at \(baseUrl).")))
            }
        } catch {
            return .failure(.init(String(localized: "Could not add that server")))
        }
    }

    public struct AddServerFailure: Error, Sendable {
        public let sentence: String
        init(_ sentence: String) { self.sentence = sentence }
    }

    /// The changes in flight, one after another, so a Test started as a field saves runs on what was typed.
    private var chain: Task<Void, Never>?

    private func change(_ change: ProviderChange) async {
        let previous = chain
        let task = Task { @MainActor in
            await previous?.value
            if await saving.run({ try await client.updateProviders(change) }) { await refresh() }
        }
        chain = task
        await task.value
    }
}
