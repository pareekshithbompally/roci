import Foundation

extension MockState {
    /// The voice in use in the demo, and its engine.
    public static let demoVoiceEngine = ReadAloudEngine.model(id: "xai::tts-1")

    /// Voices from every kind of maker: this Mac, a model to download, companies with and without a list, one with no key.
    mutating func addDemoVoices(now: Date) {
        func choice(_ provider: String, _ model: String, _ label: String, step: SetupStep? = nil) -> ModelChoice {
            let isLocal = provider == "on-device"
            return ModelChoice(
                value: isLocal ? model : "\(provider)::\(model)", provider: provider, modelId: model, label: label,
                ready: step == nil, step: step, logo: provider)
        }
        modelChoices[.speak] = ModelChoices(groups: [
            ModelChoiceGroup(
                provider: "on-device", title: "On this device", kind: .onDevice,
                choices: [choice("on-device", "soprano", "Soprano 1.1")],
                needsSetup: [
                    choice(
                        "on-device", "chatterbox", "Chatterbox Turbo",
                        step: .download(model: "chatterbox", bytes: 1_200_000_000))
                ]),
            ModelChoiceGroup(
                provider: "gemini", title: "Google Gemini", kind: .cloud,
                choices: [
                    choice("gemini", "flash-tts", "Gemini Flash TTS"),
                    choice("gemini", "flash-tts-preview", "Gemini Flash TTS Preview"),
                ]),
            ModelChoiceGroup(
                provider: "xai", title: "Grok", kind: .cloud, choices: [choice("xai", "tts-1", "Grok TTS")]),
            ModelChoiceGroup(
                provider: "openai", title: "OpenAI", kind: .cloud, choices: [choice("openai", "tts-1", "TTS 1")]),
            ModelChoiceGroup(
                provider: "groq", title: "Groq", kind: .cloud, choices: [],
                needsSetup: [choice("groq", "orpheus", "Orpheus", step: .addApiKey(provider: "groq", title: "Groq"))]),
        ])
        func voices(_ names: String, _ languages: [String]) -> [Voice] {
            names.split(separator: " ").enumerated().map { index, name in
                Voice(
                    id: name.lowercased(), name: String(name),
                    languages: languages.isEmpty ? [] : [languages[index % languages.count]])
            }
        }
        let asked = VoiceSource.company(fetchedAt: now)
        let library = VoiceList(
            voices: [Voice(id: "voice_1", name: "Reading voice", languages: ["en-GB"], origin: .own)]
                + voices("Kore Puck Charon Fenrir Aoede Leda Orus Zephyr", ["en-US", "en-GB", "hi", "es", "fr"]),
            source: asked)
        self.voices = [
            .systemVoices: VoiceList(
                voices: [
                    Voice(id: "system", name: "System voice"),
                    Voice(id: "samantha", name: "Samantha", detail: "Enhanced", languages: ["en-US"]),
                    Voice(id: "daniel", name: "Daniel", languages: ["en-GB"]),
                    Voice(id: "karen", name: "Karen", languages: ["en-AU"]),
                ], source: .device),
            .model(id: "soprano"): VoiceList(
                voices: [Voice(id: "soprano", name: "Soprano 1.1")], source: .device),
            .model(id: "gemini::flash-tts"): library,
            .model(id: "gemini::flash-tts-preview"): library,
            Self.demoVoiceEngine: VoiceList(
                voices: voices("Eve Altair Ara Atlas Carina Castor Celeste Cosmo Helios Iris Leo", ["en"]),
                source: asked),
            .model(id: "openai::tts-1"): VoiceList(
                voices: voices("Alloy Ash Ballad Coral Echo Sage", []), source: .builtIn),
        ]
        defaultModels.readAloud = ReadAloud(engine: Self.demoVoiceEngine, voice: "eve")
    }
}
