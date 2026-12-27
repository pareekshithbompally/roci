import Client
import Foundation
import Observation

/// Settings › Personalization: Prompts, Skills, Memory, Speech & Vocabulary and Model Tuning.
@Observable @MainActor
public final class PersonalizationViewModel {
    /// Where the pane's rows lead.
    public enum Route: Hashable, Sendable {
        case prompts, skills, memory, speech, languages, modelTuning
    }

    public private(set) var settings = Personalization()
    public private(set) var memories = MemoryGraph(entities: [], memories: [])
    public private(set) var tuning = ModelTuningSettings()
    public private(set) var tuningLoaded = false
    public private(set) var restartPending = false
    public let saving = SaveTracker()
    public let skills: SkillsViewModel

    let client: any BackendClient
    private var listening: Task<Void, Never>?

    public init(client: any BackendClient) {
        self.client = client
        skills = SkillsViewModel(client: client)
    }

    public func load() async {
        follow()
        await saving.load {
            async let settings = client.getPersonalization()
            async let memories = client.getMemoryGraph()
            self.settings = try await settings
            self.memories = (try? await memories) ?? self.memories
        }
        await skills.load()
    }

    /// Reads the settings again; false when they couldn't be, and what is shown stays.
    @discardableResult
    func refresh() async -> Bool {
        guard let settings = try? await client.getPersonalization() else { return false }
        self.settings = settings
        return true
    }

    /// Re-reads what the speech model does with these settings when another one is chosen.
    private func follow() {
        guard listening == nil else { return }
        let events = client.events()
        listening = Task { [weak self] in
            for await event in events {
                switch event {
                case .settingChanged(.transcriptionModel), .settingChanged(.transcriptionProvider):
                    await self?.refresh()
                case .entitiesChanged:
                    await self?.reloadMemories()
                default: break
                }
            }
        }
    }

    /// Sends one change; returns the problem's sentence when the rules refuse it (nothing saved).
    @discardableResult
    public func change(_ change: PersonalizationChange) async -> String? {
        var problem: PersonalizationProblem?
        let ok = await saving.run { problem = try await client.updatePersonalization(change) }
        await refresh()
        if let problem { return PersonalizationWords.problem(problem) }
        return ok ? nil : saving.failure
    }

    // MARK: Memory

    /// Saves a memory; returns the failure's sentence when it wasn't saved.
    public func saveMemory(_ input: MemoryInput) async -> String? {
        let ok = await saving.run { _ = try await client.saveMemory(input) }
        await reloadMemories()
        return ok ? nil : saving.failure
    }

    public func deleteMemory(_ id: String) async {
        memories.memories.removeAll { $0.id == id }
        await saving.run { try await client.deleteMemory(id: id) }
        await reloadMemories()
    }

    public func deleteAllMemories() async {
        await saving.run { try await client.deleteAllMemories() }
        await reloadMemories()
    }

    private func reloadMemories() async {
        if let graph = try? await client.getMemoryGraph() { memories = graph }
    }

    /// What a memory is about: its entity, or the user.
    public func entity(of memory: Memory) -> MemoryEntity? {
        memory.entityId.flatMap { id in memories.entities.first { $0.id == id } }
    }

    // MARK: Model Tuning

    public func loadTuning() async {
        await saving.run {
            tuning = try await client.getModelTuning()
            restartPending = await client.isEngineRestartPending()
        }
        tuningLoaded = true
    }

    public func tune(_ model: String, _ change: TuningChange) async {
        await self.change(.tune(model: model, change))
        await loadTuning()
    }

    public func restartEngine() async {
        await saving.run { try await client.restartEngine() }
        restartPending = await client.isEngineRestartPending()
    }

    /// The memory llama.cpp projects for `model` at `tokens` of context with `kv`'s cache, bytes.
    public func memory(of model: String, tokens: Int, kv: KvType) async -> Int? {
        try? await client.getModelMemory(id: model, contextTokens: tokens, kvType: kv)
    }

    public func systemPrompt() async -> String {
        (try? await client.getSystemPromptPreview()) ?? ""
    }
}

/// The words of Personalization (Rust sends the enums and problems).
enum PersonalizationWords {
    static func problem(_ problem: PersonalizationProblem) -> String {
        switch problem {
        case .tooLong(let max): String(localized: "This holds at most \(max) characters.")
        case .emptyTerm: String(localized: "Enter a term.")
        case .termTooLong(let text, let max): String(localized: "“\(text)” is longer than \(max) characters.")
        case .tooManySpellings(let max): String(localized: "A term can have at most \(max) “sounds like” spellings.")
        case .spellingHasComma: String(localized: "A spelling to remember can’t have a comma in it.")
        case .tooManyTerms(let max): String(localized: "Your vocabulary holds at most \(max) terms.")
        case .duplicateTerm(let term): String(localized: "“\(term)” is already in your vocabulary.")
        }
    }

    static func length(_ v: ResponseLength) -> String {
        switch v {
        case .brief: String(localized: "Brief")
        case .balanced: String(localized: "Balanced")
        case .detailed: String(localized: "Detailed")
        }
    }

    static func tone(_ v: ResponseTone) -> String {
        switch v {
        case .default: String(localized: "Default")
        case .direct: String(localized: "Direct")
        case .friendly: String(localized: "Friendly")
        case .formal: String(localized: "Formal")
        }
    }

    static func format(_ v: ResponseFormat) -> String {
        switch v {
        case .prose: String(localized: "Prose")
        case .auto: String(localized: "Automatic")
        case .structured: String(localized: "Structured")
        }
    }

    static func template(_ id: PromptTemplateId) -> String {
        switch id {
        case .chatStyle: String(localized: "Chat Answer Style")
        case .chatTitles: String(localized: "Chat Titles")
        case .summaryRules: String(localized: "Meeting Summary Rules")
        }
    }

    static func language(_ code: String) -> String {
        Locale.current.localizedString(forIdentifier: code) ?? code
    }

    static func names(_ languages: [SpokenLanguage]) -> String {
        languages.map { language($0.code) }.formatted(.list(type: .and))
    }

    /// Languages You Speak's value: the chosen one, or how many.
    static func chosen(_ languages: [SpokenLanguage]) -> String {
        let spoken = languages.filter(\.spoken)
        switch spoken.count {
        case 0: return String(localized: "None")
        case 1: return names(spoken)
        default: return String(localized: "\(spoken.count) languages")
        }
    }

    /// What the speech model does with the languages chosen, and which of them it can't do.
    static func languages(_ use: LanguagesUse, _ languages: [SpokenLanguage]) -> String {
        let spoken = languages.filter(\.spoken)
        let taken = spoken.filter(\.supported)
        let refused = spoken.filter { !$0.supported }
        let rule =
            switch use {
            case .fixed: String(localized: "This speech model only writes this language.")
            case .needs where taken.isEmpty:
                String(localized: "Choose at least one. This speech model can’t start without it.")
            case .first where taken.isEmpty:
                String(localized: "This speech model listens for one language. Choose the one you speak.")
            case .first:
                String(localized: "This speech model listens for one language: \(language(taken[0].code)).")
            case .detects where taken.count != 1:
                String(localized: "This speech model works out which language is being spoken.")
            case .needs where taken.count > 1:
                String(localized: "This speech model works out which of your languages is being spoken.")
            case .needs, .detects:
                String(localized: "Everything is heard as \(language(taken[0].code)). Add others if you mix them.")
            }
        guard !refused.isEmpty else { return rule }
        return rule + " " + String(localized: "It can’t do \(names(refused)).")
    }

    static let languagesTitle = String(localized: "Languages You Speak")
    static let moreLanguages = String(localized: "More Languages")
    static let searchLanguages = String(localized: "Search Languages")
    static let noneChosen = String(localized: "None chosen")
    static let noLanguagesFound = String(localized: "No languages found")
    static let unsupportedLanguage = String(localized: "This speech model can’t do this language")

    static let addTerm = String(localized: "Add Term")
    static func deleteTerm(_ term: VocabularyTerm) -> String { String(localized: "Delete “\(term.term)”?") }
    static let deleteTermNote = String(localized: "Its spellings go too.")
    static let script = String(localized: "Script")
    static let scriptNote = String(
        localized:
            "Mixed writes English words in English letters. Native writes every word in the language’s own script.")

    static func script(_ v: SpeechScript) -> String {
        switch v {
        case .native: String(localized: "Native")
        case .mixed: String(localized: "Mixed")
        }
    }

    /// Custom Vocabulary's footer: what the terms do for the speech model, then everywhere else.
    static func terms(_ use: TermsUse?) -> String {
        let everywhere = String(localized: "Notes, summaries and chat spell your terms your way.")
        return switch use {
        case .boosted, .prompted:
            String(
                localized:
                    "This speech model listens for your terms, and any Sounds Like spelling is corrected in transcripts."
            ) + " " + everywhere
        case .corrected:
            String(
                localized:
                    "This speech model can’t listen for your terms, so add a Sounds Like spelling to correct it in transcripts."
            ) + " " + everywhere
        case nil: everywhere
        }
    }

    static func boost(_ v: RecognitionBoost) -> String {
        switch v {
        case .off: String(localized: "Off")
        case .light: String(localized: "Light")
        case .normal: String(localized: "Normal")
        case .strong: String(localized: "Strong")
        }
    }

    static func style(_ v: StyleChoice) -> String {
        switch v {
        case .precise: String(localized: "Precise")
        case .balanced: String(localized: "Balanced")
        case .creative: String(localized: "Creative")
        }
    }

    static func repeats(_ v: RepeatsChoice) -> String {
        switch v {
        case .off: String(localized: "Off")
        case .light: String(localized: "Light")
        case .strong: String(localized: "Strong")
        }
    }

    static func replyTokens(_ tokens: Int) -> String {
        switch tokens {
        case 512: String(localized: "About 400 words")
        case 2048: String(localized: "About 1,500 words")
        case 8192: String(localized: "About 6,000 words")
        case -1: String(localized: "No Limit")
        default: String(localized: "\(tokens) tokens")
        }
    }

    static func thinkingTokens(_ tokens: Int) -> String {
        switch tokens {
        case 0: String(localized: "Off")
        case 512: String(localized: "About 400 words")
        case 1024: String(localized: "About 750 words")
        case 4096: String(localized: "About 3,000 words")
        case -1: String(localized: "No Limit")
        default: String(localized: "\(tokens) tokens")
        }
    }

    static func memorySaver(_ v: KvType) -> String {
        switch v {
        case .f16: String(localized: "Off")
        case .q8: String(localized: "Half")
        case .q4: String(localized: "Quarter")
        }
    }

    static func sampling(_ key: SamplingKey) -> (label: String, help: String) {
        switch key {
        case .temp:
            (
                String(localized: "Temperature"),
                String(
                    localized:
                        "How playful the model is with words. Turn it down for steady, predictable answers; turn it up for more variety and ideas, with more slip-ups."
                )
            )
        case .topP:
            (
                String(localized: "Top P"),
                String(
                    localized:
                        "How many likely words the model considers before picking one. Lower keeps it on the obvious choices; 1 lets it consider them all."
                )
            )
        case .topK:
            (
                String(localized: "Top K"),
                String(
                    localized:
                        "A hard cap on how many likely words the model chooses between. Lower keeps it focused; 0 means no cap."
                )
            )
        case .minP:
            (
                String(localized: "Min P"),
                String(
                    localized:
                        "Tells the model to ignore words that are a long shot. A little, like 0.05, cuts out odd words; 0 leaves it off."
                )
            )
        case .repeatPenalty:
            (
                String(localized: "Repeat Penalty"),
                String(
                    localized:
                        "Nudges the model away from words it just used, so it doesn’t go in circles. 1 is off; too high and it avoids words it actually needs."
                )
            )
        case .presencePenalty:
            (
                String(localized: "Presence Penalty"),
                String(
                    localized:
                        "Encourages the model to bring up something new instead of circling back to what it already said. 0 is off."
                )
            )
        case .frequencyPenalty:
            (
                String(localized: "Frequency Penalty"),
                String(
                    localized:
                        "Discourages the model from leaning on the same word or phrase again and again; the more it’s used, the stronger the push. 0 is off."
                )
            )
        case .dryMultiplier:
            (
                String(localized: "DRY Multiplier"),
                String(
                    localized:
                        "Stops the model repeating whole runs of words it already wrote (“Don’t Repeat Yourself”). Higher stops them sooner; 0 is off."
                )
            )
        case .repeatLastN:
            (
                String(localized: "Penalties Look Back"),
                String(
                    localized:
                        "How far back the repeat, presence and frequency penalties look when spotting repeats, counted in tokens (a token is about ¾ of a word). 0 turns them off."
                )
            )
        }
    }

    /// What a memory can be about, as the About menu offers it.
    static func kind(_ kind: String) -> String {
        switch kind {
        case "person": String(localized: "A Person")
        case "organization": String(localized: "An Organization")
        case "project": String(localized: "A Project")
        default: kind
        }
    }

    /// "Priya Raman (person)" or "You".
    static func about(_ entity: MemoryEntity?) -> String {
        guard let entity else { return String(localized: "You") }
        return "\(entity.name) (\(entity.entityType))"
    }
}
