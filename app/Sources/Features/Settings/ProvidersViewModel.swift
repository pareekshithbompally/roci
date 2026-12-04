import Client
import Foundation
import Observation

/// Settings › Providers: each cloud provider's switch, key, base URL and saved models, and a connection test.
@Observable @MainActor
public final class ProvidersViewModel {
    public enum Status: Equatable, Sendable {
        case on, off, needsKey
    }

    public enum Test: Equatable, Sendable {
        case idle, checking
        case connected(models: Int)
        case failed(ClientError)
    }

    public private(set) var rows: [String: Provider] = [:]
    public private(set) var keys: [String: Bool] = [:]
    /// The selected provider's detail.
    public var key = ""
    public var baseURL = ""
    public private(set) var test: Test = .idle
    /// Models the provider offers, from its last test.
    public private(set) var offered: [ListedModel] = []
    public private(set) var failure: ClientError?

    private let client: any BackendClient

    public init(client: any BackendClient) {
        self.client = client
    }

    public func load() async {
        do {
            rows = Dictionary(uniqueKeysWithValues: try await client.listProviders().map { ($0.provider, $0) })
            for provider in ProviderCatalog.all {
                keys[provider.id] = (try? await client.getApiKey(provider: provider.id))?.isEmpty == false
            }
        } catch let error as ClientError {
            failure = error
        } catch {}
    }

    public func status(of provider: ProviderCatalog) -> Status {
        guard keys[provider.id] == true else { return .needsKey }
        return rows[provider.id]?.active == true ? .on : .off
    }

    public func modelIds(of provider: ProviderCatalog) -> [String] {
        ProviderData(json: rows[provider.id]?.data).modelIds
    }

    /// Opens a provider's detail: its key and base URL.
    public func open(_ provider: ProviderCatalog) async {
        test = .idle
        offered = []
        key = (try? await client.getApiKey(provider: provider.id)) ?? ""
        baseURL = rows[provider.id]?.baseUrl ?? provider.defaultBaseURL ?? ""
    }

    public func setEnabled(_ on: Bool, for provider: ProviderCatalog) async {
        await save(ProviderInput(provider: provider.id, active: on))
    }

    /// Saves the key (and base URL) and turns the provider on.
    public func saveConnection(for provider: ProviderCatalog) async {
        let key = key.trimmingCharacters(in: .whitespacesAndNewlines)
        do {
            try await client.setApiKey(provider: provider.id, apiKey: key)
            keys[provider.id] = !key.isEmpty
        } catch let error as ClientError {
            failure = error
            return
        } catch {}
        let url = baseURL.trimmingCharacters(in: .whitespacesAndNewlines)
        await save(ProviderInput(provider: provider.id, active: !key.isEmpty, baseUrl: url.isEmpty ? nil : url))
    }

    /// Asks the provider for its models: proves the key works, and lists what can be added.
    public func testConnection(_ provider: ProviderCatalog) async {
        test = .checking
        do {
            offered = try await client.listProviderModels(provider.id)
            test = .connected(models: offered.count)
        } catch let error as ClientError {
            test = .failed(error)
        } catch {}
    }

    public func addModel(_ id: String, to provider: ProviderCatalog) async {
        var data = ProviderData(json: rows[provider.id]?.data)
        data.addModel(id)
        await save(ProviderInput(provider: provider.id, data: data.json))
    }

    public func removeModel(_ id: String, from provider: ProviderCatalog) async {
        var data = ProviderData(json: rows[provider.id]?.data)
        data.removeModel(id)
        await save(ProviderInput(provider: provider.id, data: data.json))
    }

    private func save(_ input: ProviderInput) async {
        do {
            try await client.saveProvider(input)
            failure = nil
            await load()
        } catch let error as ClientError {
            failure = error
        } catch {}
    }
}
