import Client
import Foundation
import Observation

/// A meeting done again: what to redo, and this run's own model, languages and note, and the meeting's names. Settings stay as they are.
@Observable @MainActor
public final class RedoViewModel: Identifiable {
    public enum Scope: Hashable, Sendable {
        case transcript, summary
    }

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
    /// The meeting's names; the page keeps them current while the sheet is closed.
    public internal(set) var names: [String]
    /// The name being added.
    public let search: NameSearch
    public var note = ""
    private let client: any BackendClient
    private var isLoaded = false

    init(client: any BackendClient, meeting: MeetingDetail) {
        self.client = client
        canRetranscribe = meeting.canRetranscribe
        scope = meeting.canRetranscribe ? .transcript : .summary
        lastModel = meeting.transcriptModel
        names = meeting.names
        search = NameSearch(client: client)
    }

    /// Reads the models and languages, each as Settings has it; opened again, the choices made stay.
    func load() async {
        guard !isLoaded else { return }
        async let speechModels = client.listSpeechModels()
        async let summaryModels = client.listModelChoices(.chat)
        async let personalization = client.getPersonalization()
        let defaults = (try? await client.getDefaultModels()) ?? DefaultModels()
        self.speechModels = (try? await speechModels) ?? []
        self.summaryModels = (try? await summaryModels) ?? self.summaryModels
        languages = ((try? await personalization)?.languages ?? []).filter(\.spoken)
        speech = defaults.transcription
        summary = self.summaryModels.choice(defaults.summaryModel).map {
            ModelRef(provider: $0.provider, model: $0.modelId)
        }
        isLoaded = true
    }

    /// The speech model chosen for this run.
    public var speechModel: SpeechModelOption? { option(speech) }

    /// The name of the model that wrote the transcript shown now; nil when it isn't known.
    public var lastModelName: String? { lastModel.map { option($0)?.label ?? $0.model } }

    private func option(_ ref: ModelRef?) -> SpeechModelOption? {
        speechModels.first { $0.provider == ref?.provider && $0.model == ref?.model }
    }

    /// Whether the transcript is redone too, or only the summary.
    public var redoesTranscript: Bool {
        get { scope == .transcript }
        set { scope = newValue ? .transcript : .summary }
    }

    /// The model of the step being redone.
    public var model: ModelRef? {
        get { redoesTranscript ? speech : summary }
        set { if redoesTranscript { speech = newValue } else { summary = newValue } }
    }

    /// Its name; nil until one is chosen.
    public var modelName: String? {
        redoesTranscript ? speechModel?.label : summary.flatMap(summaryModels.choice)?.label
    }

    /// Ready to run: the step's model can.
    public var canRun: Bool {
        switch scope {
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

    /// Adds a name once, and clears the field for the next.
    public func addName(_ name: String) {
        let name = name.trimmingCharacters(in: .whitespaces)
        if !name.isEmpty, !names.contains(where: { NameSearch.isSame($0, name) }) { names.append(name) }
        search.query = ""
    }

    public func removeName(_ name: String) { names.removeAll { $0 == name } }

    // MARK: What is sent

    public var step: MeetingStep { scope == .transcript ? .transcribe : .summarize }

    public var choices: RunChoices {
        switch scope {
        case .transcript:
            RunChoices(
                model: model, languages: languages.isEmpty ? nil : languages.filter(\.spoken).map(\.code),
                note: note)
        case .summary: RunChoices(model: model, note: note)
        }
    }

    /// What its summary still needs, when the transcript was done and the summary wasn't.
    var summaryChoices: RunChoices {
        RunChoices(model: scope == .summary ? summary : nil, note: note)
    }
}
