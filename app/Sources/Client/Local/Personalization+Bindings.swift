import Bindings
import Foundation

extension Personalization {
    init(_ v: Bindings.Personalization) {
        self.init()
        name = v.name
        about = v.about
        length = ResponseLength(v.length)
        tone = ResponseTone(v.tone)
        format = ResponseFormat(v.format)
        customInstructions = v.customInstructions
        templates = v.templates.map {
            PromptTemplate(id: PromptTemplateId($0.id), edited: $0.edited, text: $0.text, defaultText: $0.defaultText)
        }
        savedPrompts = v.savedPrompts.map { SavedPrompt(id: $0.id, name: $0.name, prompt: $0.prompt) }
        memoryEnabled = v.memoryEnabled
        vocabulary = v.vocabulary.map { VocabularyTerm(term: $0.term, soundsLike: $0.soundsLike) }
        recognitionBoost = RecognitionBoost(v.recognitionBoost)
        languages = v.languages.map { SpokenLanguage(code: $0.code, spoken: $0.spoken, supported: $0.supported) }
        speech = v.speech.map {
            SpeechModelUse(
                languages: LanguagesUse($0.languages), terms: TermsUse($0.terms),
                script: $0.script.map(SpeechScript.init))
        }
    }
}

extension LanguagesUse {
    init(_ v: Bindings.LanguagesUse) {
        self =
            switch v {
            case .fixed: .fixed
            case .detects: .detects
            case .needs: .needs
            case .first: .first
            }
    }
}

extension TermsUse {
    init(_ v: Bindings.TermsUse) {
        self =
            switch v {
            case .boosted: .boosted
            case .prompted: .prompted
            case .corrected: .corrected
            }
    }
}

extension SpeechScript {
    init(_ v: Bindings.SpeechScript) {
        self =
            switch v {
            case .native: .native
            case .mixed: .mixed
            }
    }
    var bindings: Bindings.SpeechScript {
        switch self {
        case .native: .native
        case .mixed: .mixed
        }
    }
}

extension ResponseLength {
    init(_ v: Bindings.ResponseLength) {
        self =
            switch v {
            case .brief: .brief
            case .balanced: .balanced
            case .detailed: .detailed
            }
    }
    var bindings: Bindings.ResponseLength {
        switch self {
        case .brief: .brief
        case .balanced: .balanced
        case .detailed: .detailed
        }
    }
}

extension ResponseTone {
    init(_ v: Bindings.ResponseTone) {
        self =
            switch v {
            case .default: .default
            case .direct: .direct
            case .friendly: .friendly
            case .formal: .formal
            }
    }
    var bindings: Bindings.ResponseTone {
        switch self {
        case .default: .default
        case .direct: .direct
        case .friendly: .friendly
        case .formal: .formal
        }
    }
}

extension ResponseFormat {
    init(_ v: Bindings.ResponseFormat) {
        self =
            switch v {
            case .prose: .prose
            case .auto: .auto
            case .structured: .structured
            }
    }
    var bindings: Bindings.ResponseFormat {
        switch self {
        case .prose: .prose
        case .auto: .auto
        case .structured: .structured
        }
    }
}

extension PromptTemplateId {
    init(_ v: Bindings.PromptTemplateId) {
        self =
            switch v {
            case .chatStyle: .chatStyle
            case .chatTitles: .chatTitles
            case .summaryRules: .summaryRules
            }
    }
    var bindings: Bindings.PromptTemplateId {
        switch self {
        case .chatStyle: .chatStyle
        case .chatTitles: .chatTitles
        case .summaryRules: .summaryRules
        }
    }
}

extension RecognitionBoost {
    init(_ v: Bindings.RecognitionBoost) {
        self =
            switch v {
            case .off: .off
            case .light: .light
            case .normal: .normal
            case .strong: .strong
            }
    }
    var bindings: Bindings.RecognitionBoost {
        switch self {
        case .off: .off
        case .light: .light
        case .normal: .normal
        case .strong: .strong
        }
    }
}

extension KvType {
    init(_ v: Bindings.KvType) {
        self =
            switch v {
            case .f16: .f16
            case .q80: .q8
            case .q40: .q4
            }
    }
    var bindings: Bindings.KvType {
        switch self {
        case .f16: .f16
        case .q8: .q80
        case .q4: .q40
        }
    }
}

extension StyleChoice {
    init(_ v: Bindings.StyleChoice) {
        self =
            switch v {
            case .precise: .precise
            case .balanced: .balanced
            case .creative: .creative
            }
    }
    var bindings: Bindings.StyleChoice {
        switch self {
        case .precise: .precise
        case .balanced: .balanced
        case .creative: .creative
        }
    }
}

extension RepeatsChoice {
    init(_ v: Bindings.RepeatsChoice) {
        self =
            switch v {
            case .off: .off
            case .light: .light
            case .strong: .strong
            }
    }
    var bindings: Bindings.RepeatsChoice {
        switch self {
        case .off: .off
        case .light: .light
        case .strong: .strong
        }
    }
}

extension SamplingKey {
    init(_ v: Bindings.SamplingKey) {
        self =
            switch v {
            case .temp: .temp
            case .topP: .topP
            case .topK: .topK
            case .minP: .minP
            case .repeatPenalty: .repeatPenalty
            case .presencePenalty: .presencePenalty
            case .frequencyPenalty: .frequencyPenalty
            case .dryMultiplier: .dryMultiplier
            case .repeatLastN: .repeatLastN
            }
    }
    var bindings: Bindings.SamplingKey {
        switch self {
        case .temp: .temp
        case .topP: .topP
        case .topK: .topK
        case .minP: .minP
        case .repeatPenalty: .repeatPenalty
        case .presencePenalty: .presencePenalty
        case .frequencyPenalty: .frequencyPenalty
        case .dryMultiplier: .dryMultiplier
        case .repeatLastN: .repeatLastN
        }
    }
}

extension TuningChange {
    var bindings: Bindings.TuningChange {
        switch self {
        case .style(let c): .style(choice: c.bindings)
        case .repeats(let c): .repeats(choice: c.bindings)
        case .replyTokens(let t): .replyTokens(tokens: Int64(t))
        case .thinkingTokens(let t): .thinkingTokens(tokens: Int64(t))
        case .contextTokens(let t): .contextTokens(tokens: Int64(t))
        case .memorySaver(let k): .memorySaver(kind: k.bindings)
        case .speedUp(let on): .speedUp(on: on)
        case .sampling(let key, let value): .sampling(key: key.bindings, value: value)
        case .restore: .restore
        }
    }
}

extension PersonalizationChange {
    var bindings: Bindings.PersonalizationChange {
        switch self {
        case .setName(let v): .setName(name: v)
        case .setAbout(let v): .setAbout(about: v)
        case .setLength(let v): .setLength(length: v.bindings)
        case .setTone(let v): .setTone(tone: v.bindings)
        case .setFormat(let v): .setFormat(format: v.bindings)
        case .setCustomInstructions(let v): .setCustomInstructions(text: v)
        case .setTemplate(let id, let text): .setTemplate(id: id.bindings, text: text)
        case .savePrompt(let id, let name, let prompt): .savePrompt(id: id, name: name, prompt: prompt)
        case .deletePrompt(let id): .deletePrompt(id: id)
        case .setMemoryEnabled(let on): .setMemoryEnabled(on: on)
        case .saveTerm(let previous, let term, let soundsLike):
            .saveTerm(previous: previous, term: term, soundsLike: soundsLike)
        case .deleteTerm(let term): .deleteTerm(term: term)
        case .setRecognitionBoost(let b): .setRecognitionBoost(boost: b.bindings)
        case .setLanguageSpoken(let code, let spoken): .setLanguageSpoken(code: code, spoken: spoken)
        case .setSpeechScript(let s): .setSpeechScript(script: s.bindings)
        case .tune(let model, let change): .tune(model: model, change: change.bindings)
        }
    }
}

extension PersonalizationProblem {
    init(_ v: Bindings.PersonalizationProblem) {
        self =
            switch v {
            case .tooLong(let max): .tooLong(max: Int(max))
            case .emptyTerm: .emptyTerm
            case .termTooLong(let text, let max): .termTooLong(text, max: Int(max))
            case .tooManySpellings(let max): .tooManySpellings(max: Int(max))
            case .spellingHasComma: .spellingHasComma
            case .tooManyTerms(let max): .tooManyTerms(max: Int(max))
            case .duplicateTerm(let term): .duplicateTerm(term)
            case .promptNeedsNameAndText: .promptNeedsNameAndText
            case .tooManyPrompts(let max): .tooManyPrompts(max: Int(max))
            }
    }
}

extension ModelTuning {
    init(_ v: Bindings.ModelTuning) {
        self.init(
            replyTokens: v.replyTokens.map(Int.init), thinkingTokens: v.thinkingTokens.map(Int.init),
            contextTokens: v.contextTokens.map(Int.init), memorySaver: v.memorySaver.map(KvType.init),
            speedUp: v.speedUp)
    }
}

extension ModelTuningSettings {
    init(_ v: Bindings.ModelTuningSettings) {
        self.init()
        models = v.models.map {
            TuningModel(
                id: $0.id, name: $0.name, maker: $0.maker, bytes: Int($0.bytes), quant: $0.quant,
                maxContext: $0.maxContext.map(Int.init), drafts: $0.drafts, reasoning: $0.reasoning,
                resolved: ModelTuning($0.resolved), samplingValues: $0.samplingValues,
                style: $0.style.map(StyleChoice.init), repeats: $0.repeats.map(RepeatsChoice.init),
                contextOptions: $0.contextOptions.map(Int.init), tuned: $0.tuned)
        }
        replyTokensOptions = v.replyTokensOptions.map(Int.init)
        thinkingTokensOptions = v.thinkingTokensOptions.map(Int.init)
        sampling = v.sampling.map {
            SamplingRange(key: SamplingKey($0.key), min: $0.min, max: $0.max, step: $0.step)
        }
    }
}
