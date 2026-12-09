import Client
import Foundation
import Observation

/// Settings › Providers › On this device: Apple Intelligence, the downloadable models, where they are kept, and the
/// engine's memory settings. Availability, sizes, options and what Restart applies all come from Rust.
@Observable @MainActor
public final class OnDeviceViewModel {
    public private(set) var models: [LocalModel] = []
    /// Downloads in progress: the fraction done, nil while preparing.
    public private(set) var progress: [String: Double?] = [:]
    /// A download that failed, by model: its sentence.
    public private(set) var downloadFailures: [String: String] = [:]
    public private(set) var appleIntelligence = IntegrationSetting()
    public private(set) var appleAvailability: OnDeviceAvailability = .unknown
    public private(set) var modelDirectory: String?
    public private(set) var directoryRefused = false
    public private(set) var engine = EngineSettings()
    public let saving = SaveTracker()

    private let client: any BackendClient
    private let system: any SystemServices
    private var listening: Task<Void, Never>?

    public init(client: any BackendClient, system: any SystemServices) {
        self.client = client
        self.system = system
    }

    public var hasEngine: Bool { client.capabilities().llamaServer }

    public func load() async {
        await saving.load {
            async let models = client.listLocalModels()
            async let apple = client.getIntegration(.appleIntelligence)
            async let directory = client.getModelDirectory()
            async let engine = client.getEngineSettings()
            self.appleAvailability = await client.getAppleIntelligenceStatus()
            self.models = try await models
            self.appleIntelligence = try await apple
            self.modelDirectory = try await directory
            self.engine = try await engine
        }
        follow()
    }

    /// The models of these kinds, in the catalog's order.
    public func models(of kinds: [LocalModelKind]) -> [LocalModel] { models.filter { kinds.contains($0.kind) } }

    /// Whether every one of search's models is downloaded (Refine results needs them).
    public var hasSearchModels: Bool {
        let search = models(of: LocalModelKind.search)
        return !search.isEmpty && search.allSatisfy(\.installed)
    }

    // MARK: Apple Intelligence

    public func setAppleIntelligence(_ on: Bool) async {
        if on, appleAvailability == .appleIntelligenceOff {
            system.openSettings(.appleIntelligence)
            return
        }
        appleIntelligence.enabled = on
        if !(await saving.run { try await client.updateIntegration(.appleIntelligence, .setEnabled(on)) }) {
            if let saved = try? await client.getIntegration(.appleIntelligence) { appleIntelligence = saved }
        }
    }

    // MARK: Downloads

    /// Starts a download; returns the failure's sentence when it didn't start (its progress is cleared).
    @discardableResult public func download(_ id: String) async -> String? {
        downloadFailures[id] = nil
        progress[id] = .some(nil)
        guard await saving.run({ try await client.startModelDownload(id: id) }) else {
            progress[id] = nil
            return saving.failure
        }
        return nil
    }

    /// Stops a download; the part already here stays, so Download resumes it.
    public func cancel(_ id: String) async {
        await saving.run { try await client.cancelModelDownload(id: id) }
        progress[id] = nil
        await reloadModels()
    }

    // MARK: Several models one job needs, as one item (search's embedding and reranker)

    /// Whether any of `group` is downloading.
    public func isDownloading(_ group: [LocalModel]) -> Bool { group.contains { progress[$0.id] != nil } }

    /// How far `group` is downloaded together (a model already here counts as done); nil while none has started.
    public func fraction(_ group: [LocalModel]) -> Double? {
        let parts = group.map { $0.installed ? 1 : progress[$0.id].flatMap(\.self) }
        guard parts.contains(where: { $0 != nil }), !group.isEmpty else { return nil }
        return parts.map { $0 ?? 0 }.reduce(0, +) / Double(group.count)
    }

    /// Downloads every model of `group` not yet here.
    public func download(_ group: [LocalModel]) async {
        for local in group where !local.installed && progress[local.id] == nil {
            await download(local.id)
        }
    }

    /// Stops `group`'s downloads.
    public func cancel(_ group: [LocalModel]) async {
        for local in group where progress[local.id] != nil {
            await cancel(local.id)
        }
    }

    public func delete(_ id: String) async {
        await saving.run { try await client.deleteModel(id: id) }
        await reloadModels()
    }

    // MARK: Folder, memory

    public func chooseDirectory() async {
        guard let folder = await system.chooseFolder(prompt: String(localized: "Choose a model directory")) else {
            return
        }
        await setDirectory(folder.path)
    }

    public func useAppFolder() async { await setDirectory(nil) }

    private func setDirectory(_ path: String?) async {
        await saving.run {
            directoryRefused = !(try await client.setModelDirectory(path))
            modelDirectory = try await client.getModelDirectory()
        }
        await reloadModels()
    }

    public func update(_ change: EngineChange) async {
        await saving.run {
            try await client.updateEngine(change)
            engine = try await client.getEngineSettings()
        }
    }

    public func restartEngine() async {
        await saving.run {
            try await client.restartEngine()
            engine = try await client.getEngineSettings()
        }
    }

    // MARK: Events

    private func reloadModels() async {
        if let models = try? await client.listLocalModels() { self.models = models }
    }

    private func follow() {
        guard listening == nil else { return }
        let events = client.events()
        listening = Task { [weak self] in
            for await event in events {
                guard let self else { return }
                switch event {
                case .modelDownloadProgressed(let id, let done, let total):
                    progress[id] = total > 0 ? Double(done) / Double(total) : nil
                case .modelDownloadFinished(let id, let error, _):
                    // A cancel isn't a failure (the part downloaded stays for a resume).
                    progress[id] = nil
                    if let error { downloadFailures[id] = error }
                    await reloadModels()
                case .settingChanged(.modelIdleMinutes), .settingChanged(.onDeviceEngine):
                    if let engine = try? await client.getEngineSettings() { self.engine = engine }
                default: break
                }
            }
        }
    }
}
