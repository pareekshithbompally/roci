import Client
import Foundation
import Observation

/// Settings › Providers: the rows Rust reads (catalog, saved rows, statuses), changed one field at a time.
@Observable @MainActor
public final class ProvidersViewModel {
    public enum Test: Equatable, Sendable {
        case idle, checking
        case done(ConnectionCheck)
    }

    public private(set) var settings = ProviderSettings()
    /// The open provider's key and base URL, as typed.
    public var key = ""
    public var baseURL = ""
    public private(set) var test: Test = .idle
    /// Models the open provider lists (Add Model).
    public private(set) var offered: [ListedModel] = []
    /// The last failed load or save, shown under the pane's header.
    public let saving = SaveTracker()

    private let client: any BackendClient

    public init(client: any BackendClient) {
        self.client = client
    }

    /// This device's known ports were scanned: the servers section is complete.
    public private(set) var scanned = false

    /// The saved and catalog rows first, then the servers once this device is scanned.
    public func load() async {
        await saving.load { settings = try await client.listProviderSettings(scanThisDevice: false) }
        await rescan()
    }

    /// A Rescan is running.
    public private(set) var rescanning = false

    /// Scans this device's known ports for servers (Rescan).
    public func rescan() async {
        rescanning = true
        await saving.run(failing: String(localized: "Couldn’t rescan servers")) {
            settings = try await client.listProviderSettings(scanThisDevice: true)
        }
        rescanning = false
        scanned = true
    }

    private func refresh() async {
        await saving.run { settings = try await client.listProviderSettings(scanThisDevice: false) }
    }

    public func row(_ provider: String) -> ProviderSetting? {
        (settings.providers + settings.servers).first { $0.provider == provider }
    }

    /// Opens a provider's detail: its key and base URL.
    public func open(_ provider: String) async {
        test = .idle
        offered = []
        key = row(provider)?.apiKey ?? ""
        baseURL = row(provider)?.baseUrl ?? ""
    }

    public func setEnabled(_ on: Bool, for provider: String) async {
        await change(.setActive(provider: provider, on: on))
    }

    public func saveKey(for provider: String) async {
        await change(.setApiKey(provider: provider, key: key))
    }

    public func saveBaseURL(for provider: String) async {
        await change(.setBaseUrl(provider: provider, url: baseURL))
    }

    /// Asks the provider for its models: proves the key works, saves the outcome, and lists what can be added.
    public func testConnection(_ provider: String) async {
        test = .checking
        let ok = await saving.run { test = .done(try await client.testProvider(provider)) }
        if !ok { test = .idle }
        if case .done(let check) = test, check.ok {
            offered = (try? await client.listProviderModels(provider)) ?? []
        }
        await refresh()
    }

    public func addModel(_ id: String, to provider: String) async {
        await change(.addModel(provider: provider, model: id))
    }

    public func removeModel(_ id: String, from provider: String) async {
        await change(.removeModel(provider: provider, model: id))
    }

    private func change(_ change: ProviderChange) async {
        if await saving.run({ try await client.updateProviders(change) }) { await refresh() }
    }
}
