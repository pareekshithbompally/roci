import Client
import Foundation
import Observation

/// A meeting done again: what to redo, and this run's own model, languages, names and note. Settings stay as they are.
@Observable @MainActor
public final class RedoViewModel {
    public enum Scope: Hashable, Sendable {
        case transcript, summary
    }

    /// How many People matches the names field offers at once.
    private static let suggestionLimit = 4

    public var scope: Scope
    /// The recording is still there to transcribe again.
    public let canRetranscribe: Bool
    /// The model that wrote the transcript shown now.
    private let lastModel: ModelRef?
    public private(set) var speechModels: [SpeechModelOption] = []
    public private(set) var summaryModels = ModelChoices(groups: [])
    public var speech: ModelRef?
    public var summary: ModelRef?
    /// The languages the user speaks; `spoken` is this run's tick.
    public private(set) var languages: [SpokenLanguage] = []
    public private(set) var names: [String]
    /// The name being typed, and who or what is known by it.
    public var query = ""
    public private(set) var suggestions: [Entity] = []
    public var note = ""
    private let client: any BackendClient
    private var isLoaded = false

    init(client: any BackendClient, meeting: MeetingDetail) {
        self.client = client
        canRetranscribe = meeting.canRetranscribe
        scope = meeting.canRetranscribe ? .transcript : .summary
        lastModel = meeting.transcriptModel
        names = meeting.names
    }

    /// Reads the models and languages, each as Settings has it; opened again, the choices made stay.
    public func load() async {
        guard !isLoaded else { return }
        async let speechModels = client.listSpeechModels()
        async let summaryModels = client.listModelChoices(.chat)
        async let personalization = client.getPersonalization()
        let defaults = (try? await client.getDefaultModels()) ?? DefaultModels()
        self.speechModels = (try? await speechModels) ?? []
        self.summaryModels = (try? await summaryModels) ?? self.summaryModels
        languages = ((try? await personalization)?.languages ?? []).filter(\.spoken)
        speech = defaults.transcription
        let key = defaults.analyzeModel.isEmpty ? defaults.chatModel : defaults.analyzeModel
        summary = self.summaryModels.choice(key).map { ModelRef(provider: $0.provider, model: $0.modelId) }
        isLoaded = true
    }

    /// The speech model chosen for this run.
    public var speechModel: SpeechModelOption? { option(speech) }

    /// The name of the model that wrote the transcript shown now; nil when it isn't known.
    public var lastModelName: String? { lastModel.map { option($0)?.label ?? $0.model } }

    private func option(_ ref: ModelRef?) -> SpeechModelOption? {
        speechModels.first { $0.provider == ref?.provider && $0.model == ref?.model }
    }

    /// Ready to run: the step's model can, and no name is left half typed (Return adds it).
    public var canRun: Bool {
        guard typedName.isEmpty else { return false }
        return switch scope {
        case .transcript: speechModel?.ready == true
        case .summary: summary.flatMap(summaryModels.choice)?.ready == true
        }
    }

    /// Ticks a language on or off for this run; the last one stays on.
    public func toggleLanguage(_ code: String) {
        guard let index = languages.firstIndex(where: { $0.code == code }) else { return }
        if languages[index].spoken, languages.filter(\.spoken).count == 1 { return }
        languages[index].spoken.toggle()
    }

    // MARK: Names

    private var typedName: String { query.trimmingCharacters(in: .whitespaces) }

    /// The typed name, when nothing offered is already it.
    public var newName: String? {
        guard !typedName.isEmpty, !suggestions.contains(where: { isSame($0.name, typedName) }) else { return nil }
        return typedName
    }

    /// Who and what is known by the typed name, but for those already added.
    public func search() async {
        guard !typedName.isEmpty else { return suggestions = [] }
        let found = (try? await client.findEntities(query: typedName, kind: nil, limit: Self.suggestionLimit)) ?? []
        guard !Task.isCancelled else { return }
        suggestions = found.map(\.entity).filter { entity in !names.contains { isSame($0, entity.name) } }
    }

    /// Adds a name once, and clears the field for the next.
    public func addName(_ name: String) {
        let name = name.trimmingCharacters(in: .whitespaces)
        if !name.isEmpty, !names.contains(where: { isSame($0, name) }) { names.append(name) }
        query = ""
        suggestions = []
    }

    public func removeName(_ name: String) { names.removeAll { $0 == name } }

    private func isSame(_ a: String, _ b: String) -> Bool { a.localizedCaseInsensitiveCompare(b) == .orderedSame }

    // MARK: What is sent

    public var step: MeetingStep { scope == .transcript ? .transcribe : .summarize }

    public var choices: RunChoices {
        switch scope {
        case .transcript:
            RunChoices(
                model: speech, languages: languages.isEmpty ? nil : languages.filter(\.spoken).map(\.code),
                names: names, note: note)
        case .summary: RunChoices(model: summary, names: names, note: note)
        }
    }

    /// What its summary still needs, when the transcript was done and the summary wasn't.
    var summaryChoices: RunChoices {
        RunChoices(model: scope == .summary ? summary : nil, names: names, note: note)
    }
}
