import Foundation

/// Settings › Personalization as Rust reads it.
public struct Personalization: Sendable, Hashable {
    public var name = ""
    public var about = ""
    public var length: ResponseLength = .balanced
    public var tone: ResponseTone = .default
    public var format: ResponseFormat = .auto
    public var customInstructions = ""
    public var templates: [PromptTemplate] = []
    public var savedPrompts: [SavedPrompt] = []
    public var memoryEnabled = true
    public var vocabulary: [VocabularyTerm] = []
    public var recognitionBoost: RecognitionBoost = .normal
    /// The languages the user speaks, in the order chosen, then the others the chosen speech model takes.
    public var languages: [SpokenLanguage] = []
    /// What the chosen speech model does with these settings; nil while none is chosen.
    public var speech: SpeechModelUse?

    public init() {}

    /// Responses are fixed by an edited Chat Answer Style.
    public var styleEdited: Bool { templates.first { $0.id == .chatStyle }?.edited == true }
}

public enum ResponseLength: Sendable, Hashable, CaseIterable { case brief, balanced, detailed }
public enum ResponseTone: Sendable, Hashable, CaseIterable { case `default`, direct, friendly, formal }
public enum ResponseFormat: Sendable, Hashable, CaseIterable { case prose, auto, structured }
public enum PromptTemplateId: Sendable, Hashable, CaseIterable { case chatStyle, chatTitles, summaryRules }
public enum RecognitionBoost: Sendable, Hashable, CaseIterable { case off, light, normal, strong }
public enum SpeechScript: Sendable, Hashable, CaseIterable { case native, mixed }
/// How a speech model uses the vocabulary: leans toward the terms, reads them first, or only has its text corrected.
public enum TermsUse: Sendable, Hashable { case boosted, prompted, corrected }
/// How a speech model uses the languages spoken: it has one, detects any, needs some to choose among, or runs in the first.
public enum LanguagesUse: Sendable, Hashable { case fixed, detects, needs, first }

/// A language in Languages You Speak, as the speech model spells it (BCP 47).
public struct SpokenLanguage: Sendable, Hashable, Identifiable {
    public var id: String { code }
    public var code: String
    public var spoken: Bool
    /// The chosen speech model takes it.
    public var supported: Bool

    public init(code: String, spoken: Bool = false, supported: Bool = true) {
        self.code = code
        self.spoken = spoken
        self.supported = supported
    }
}

/// What a speech model does with the languages, the script and the vocabulary.
public struct SpeechModelUse: Sendable, Hashable {
    public var languages: LanguagesUse
    public var terms: TermsUse
    /// The script in use, for a model that writes both.
    public var script: SpeechScript?

    public init(languages: LanguagesUse, terms: TermsUse, script: SpeechScript? = nil) {
        self.languages = languages
        self.terms = terms
        self.script = script
    }
}

public struct PromptTemplate: Sendable, Hashable, Identifiable {
    public var id: PromptTemplateId
    public var edited: Bool
    /// The text in use: the user's, or the default for the current responses.
    public var text: String
    public var defaultText: String

    public init(id: PromptTemplateId, edited: Bool = false, text: String = "", defaultText: String = "") {
        self.id = id
        self.edited = edited
        self.text = text
        self.defaultText = defaultText
    }
}

public struct SavedPrompt: Sendable, Hashable, Identifiable {
    public var id: String
    public var name: String
    public var prompt: String

    public init(id: String, name: String, prompt: String) {
        self.id = id
        self.name = name
        self.prompt = prompt
    }
}

public struct VocabularyTerm: Sendable, Hashable, Identifiable {
    public var id: String { term }
    public var term: String
    public var soundsLike: [String]

    public init(term: String, soundsLike: [String] = []) {
        self.term = term
        self.soundsLike = soundsLike
    }
}

/// One change to Personalization.
public enum PersonalizationChange: Sendable, Hashable {
    case setName(String)
    case setAbout(String)
    case setLength(ResponseLength)
    case setTone(ResponseTone)
    case setFormat(ResponseFormat)
    case setCustomInstructions(String)
    /// nil or Roci's text: back to the default.
    case setTemplate(PromptTemplateId, text: String?)
    /// nil id: a new prompt.
    case savePrompt(id: String?, name: String, prompt: String)
    case deletePrompt(String)
    case setMemoryEnabled(Bool)
    /// `previous`: the term being edited; `soundsLike` as typed (commas between).
    case saveTerm(previous: String?, term: String, soundsLike: String)
    case deleteTerm(String)
    case setRecognitionBoost(RecognitionBoost)
    /// Adds a language after the others spoken, or removes it.
    case setLanguageSpoken(String, Bool)
    case setSpeechScript(SpeechScript)
    case tune(model: String, TuningChange)
}

/// Why a change wasn't saved.
public enum PersonalizationProblem: Sendable, Hashable, Error {
    case tooLong(max: Int)
    case emptyTerm
    case termTooLong(String, max: Int)
    case tooManySpellings(max: Int)
    case spellingHasComma
    case tooManyTerms(max: Int)
    case duplicateTerm(String)
    case promptNeedsNameAndText
    case tooManyPrompts(max: Int)
}

// MARK: Model Tuning

public enum KvType: Sendable, Hashable, CaseIterable { case f16, q8, q4 }
public enum StyleChoice: Sendable, Hashable, CaseIterable { case precise, balanced, creative }
public enum RepeatsChoice: Sendable, Hashable, CaseIterable { case off, light, strong }
public enum SamplingKey: Sendable, Hashable, CaseIterable {
    case temp, topP, topK, minP, repeatPenalty, presencePenalty, frequencyPenalty, dryMultiplier, repeatLastN
}

/// One chat model's options (nil: llama.cpp's own).
public struct ModelTuning: Sendable, Hashable {
    public var replyTokens: Int?
    public var thinkingTokens: Int?
    public var contextTokens: Int?
    public var memorySaver: KvType?
    public var speedUp = true

    public init(
        replyTokens: Int? = nil, thinkingTokens: Int? = nil, contextTokens: Int? = nil, memorySaver: KvType? = nil,
        speedUp: Bool = true
    ) {
        self.replyTokens = replyTokens
        self.thinkingTokens = thinkingTokens
        self.contextTokens = contextTokens
        self.memorySaver = memorySaver
        self.speedUp = speedUp
    }
}

public enum TuningChange: Sendable, Hashable {
    case style(StyleChoice)
    case repeats(RepeatsChoice)
    case replyTokens(Int)
    case thinkingTokens(Int)
    case contextTokens(Int)
    case memorySaver(KvType)
    case speedUp(Bool)
    /// nil: back to its default.
    case sampling(SamplingKey, value: Double?)
    case restore
}

public struct SamplingRange: Sendable, Hashable {
    public var key: SamplingKey
    public var min: Double
    public var max: Double
    public var step: Double

    public init(key: SamplingKey, min: Double, max: Double, step: Double) {
        self.key = key
        self.min = min
        self.max = max
        self.step = step
    }
}

public struct TuningModel: Sendable, Hashable, Identifiable {
    public var id: String
    public var name: String
    public var maker: String
    public var bytes: Int
    public var quant: String?
    public var maxContext: Int?
    public var drafts: Bool
    public var reasoning: Bool
    public var resolved: ModelTuning
    /// The Advanced sheet's values, in `ModelTuningSettings.sampling`'s order.
    public var samplingValues: [Double]
    /// nil: Custom.
    public var style: StyleChoice?
    public var repeats: RepeatsChoice?
    public var contextOptions: [Int]
    /// The user changed something.
    public var tuned: Bool

    public init(
        id: String, name: String, maker: String = "", bytes: Int = 0, quant: String? = nil, maxContext: Int? = nil,
        drafts: Bool = false, reasoning: Bool = false, resolved: ModelTuning = .init(), samplingValues: [Double] = [],
        style: StyleChoice? = .balanced, repeats: RepeatsChoice? = .off, contextOptions: [Int] = [], tuned: Bool = false
    ) {
        self.id = id
        self.name = name
        self.maker = maker
        self.bytes = bytes
        self.quant = quant
        self.maxContext = maxContext
        self.drafts = drafts
        self.reasoning = reasoning
        self.resolved = resolved
        self.samplingValues = samplingValues
        self.style = style
        self.repeats = repeats
        self.contextOptions = contextOptions
        self.tuned = tuned
    }
}

public struct ModelTuningSettings: Sendable, Hashable {
    public var models: [TuningModel] = []
    public var replyTokensOptions: [Int] = []
    public var thinkingTokensOptions: [Int] = []
    public var sampling: [SamplingRange] = []

    public init() {}
}
