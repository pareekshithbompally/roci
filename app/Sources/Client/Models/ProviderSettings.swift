import Foundation

/// Settings › Providers as Rust reads it: the cloud catalog (then remote Ollama, then other saved services), and the
/// servers.
public struct ProviderSettings: Sendable, Hashable {
    public var providers: [ProviderSetting]
    public var servers: [ProviderSetting]
    /// The apps a server can be named as (its Server app picker), in order.
    public var serverApps: [ServerAppOption]

    public init(providers: [ProviderSetting] = [], servers: [ProviderSetting] = [], serverApps: [ServerAppOption] = [])
    {
        self.providers = providers
        self.servers = servers
        self.serverApps = serverApps
    }
}

/// An app a server can be named as.
public struct ServerAppOption: Sendable, Hashable, Identifiable {
    public var id: String
    public var title: String
    /// Its logo tile's key; nil: the neutral server glyph.
    public var logo: String?

    public init(id: String, title: String, logo: String?) {
        self.id = id
        self.title = title
        self.logo = logo
    }
}

/// Where a provider runs.
public enum ProviderKind: Sendable, Hashable {
    case cloud
    /// An OpenAI-compatible server the user runs.
    case server
    case onDevice
}

/// A provider's state; the app words and colours it.
public enum ProviderStatus: Sendable, Hashable {
    case off, needsKey, needsBaseUrl, cantConnect, on, notRunning
    case models(count: Int)
    /// Not probed this time: the last probe's status stands.
    case unchecked
}

/// Why Test Connection failed.
public enum ConnectionFailure: Sendable, Hashable {
    case unauthorized, forbidden, notFound
    case network(baseUrl: String)
    /// In the provider's words.
    case other(message: String)
}

/// The last Test Connection.
public struct ConnectionCheck: Sendable, Hashable {
    public var ok: Bool
    public var at: Date
    public var models: Int?
    public var failure: ConnectionFailure?

    public init(ok: Bool, at: Date, models: Int? = nil, failure: ConnectionFailure? = nil) {
        self.ok = ok
        self.at = at
        self.models = models
        self.failure = failure
    }
}

/// What a model can do beyond text in and out (chips, menu lines).
public enum ModelFeature: Sendable, Hashable, CaseIterable {
    case vision, audio, video, pdf, tools, thinking
}

/// A feature a model has, marked when it rests on a guess.
public struct ShownFeature: Sendable, Hashable {
    public var feature: ModelFeature
    public var guessed: Bool

    public init(feature: ModelFeature, guessed: Bool) {
        self.feature = feature
        self.guessed = guessed
    }
}

/// A model saved on a provider, as its row shows it.
public struct ProviderModel: Sendable, Hashable, Identifiable {
    public var id: String
    /// The name shown.
    public var name: String
    /// The user's rename.
    public var displayName: String?
    public var features: [ShownFeature]
    public var overrides: ModelOverrides

    public init(
        id: String, name: String, displayName: String? = nil, features: [ShownFeature] = [],
        overrides: ModelOverrides = .init()
    ) {
        self.id = id
        self.name = name
        self.displayName = displayName
        self.features = features
        self.overrides = overrides
    }
}

/// One provider as Settings › Providers shows it.
public struct ProviderSetting: Sendable, Hashable, Identifiable {
    public var id: String { provider }
    public var provider: String
    public var kind: ProviderKind
    public var title: String
    /// Its logo tile's key; nil: the neutral server glyph.
    public var logo: String?
    /// A server's `host:port`.
    public var host: String?
    /// A server's app id, fixed for a known port's server.
    public var serverApp: String?
    /// A known app's port: its app can't be changed.
    public var knownServer: Bool
    /// It has a saved row.
    public var saved: Bool
    public var active: Bool
    public var apiKey: String?
    /// A server's base URL (a cloud provider's endpoint is fixed).
    public var baseUrl: String?
    /// A known server's own address (the Base URL field's placeholder).
    public var defaultBaseUrl: String?
    public var needsKey: Bool
    public var testable: Bool
    public var browseUrl: URL?
    /// Where the user gets an API key.
    public var keysUrl: URL?
    public var status: ProviderStatus
    public var check: ConnectionCheck?
    public var models: [ProviderModel]

    public init(
        provider: String, kind: ProviderKind = .cloud, title: String, logo: String? = nil, host: String? = nil,
        serverApp: String? = nil, knownServer: Bool = false, saved: Bool = false, active: Bool = false,
        apiKey: String? = nil, baseUrl: String? = nil, defaultBaseUrl: String? = nil,
        needsKey: Bool = true, testable: Bool = true, browseUrl: URL? = nil, keysUrl: URL? = nil,
        status: ProviderStatus = .off,
        check: ConnectionCheck? = nil, models: [ProviderModel] = []
    ) {
        self.provider = provider
        self.kind = kind
        self.title = title
        self.logo = logo ?? (kind == .server ? nil : provider)
        self.host = host
        self.serverApp = serverApp
        self.knownServer = knownServer
        self.saved = saved
        self.active = active
        self.apiKey = apiKey
        self.baseUrl = baseUrl
        self.defaultBaseUrl = defaultBaseUrl
        self.needsKey = needsKey
        self.testable = testable
        self.browseUrl = browseUrl
        self.keysUrl = keysUrl
        self.status = status
        self.check = check
        self.models = models
    }
}

/// One change to a provider; the rest of its row is kept.
public enum ProviderChange: Sendable, Hashable {
    case setActive(provider: String, on: Bool)
    /// The first key turns the provider on; an empty key removes it.
    case setApiKey(provider: String, key: String)
    /// nil or empty: the default.
    case setBaseUrl(provider: String, url: String?)
    case setServerApp(provider: String, app: String?)
    case addModel(provider: String, model: String)
    case removeModel(provider: String, model: String)
    case renameModel(provider: String, model: String, name: String?)
    case setModelOverride(provider: String, model: String, feature: ModelFeature, value: Bool?)
    /// The user's price per million tokens and per minute of audio; all nil clears it. Rust checks the rates and prices
    /// the model's earlier calls.
    case setModelPrice(provider: String, model: String, inputPer1m: Double?, outputPer1m: Double?, perMinute: Double?)
}

/// What Add Server did.
public enum AddServerOutcome: Sendable, Hashable {
    case saved(provider: String)
    case invalid
    case needsHttps
    case noAnswer(baseUrl: String)
}

/// How much reading the providers probes.
public enum ProviderScan: Sendable, Hashable {
    /// Nothing: instant (after a change); servers come back `unchecked`.
    case none
    /// The saved servers.
    case saved
    /// The saved servers and this device's known ports (Rescan).
    case thisDevice
}
