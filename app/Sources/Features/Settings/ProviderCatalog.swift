import Foundation

/// The cloud providers Settings › Providers offers, as the old app listed them.
public struct ProviderCatalog: Identifiable, Hashable, Sendable {
    public let id: String
    public let title: String
    /// Providers that take a base URL besides the key (OpenRouter).
    public let defaultBaseURL: String?
    /// Where the provider lists its models.
    public let modelsURL: URL?

    public static let all: [ProviderCatalog] = [
        .init(id: "openai", title: "OpenAI", modelsURL: "https://developers.openai.com/api/docs/models"),
        .init(id: "anthropic", title: "Anthropic", modelsURL: "https://platform.claude.com/docs/en/models/overview"),
        .init(id: "gemini", title: "Gemini", modelsURL: "https://aistudio.google.com/docs/models"),
        .init(
            id: "openrouter", title: "OpenRouter", defaultBaseURL: "https://openrouter.ai/api/v1",
            modelsURL: "https://openrouter.ai/models"),
        .init(id: "mistral", title: "Mistral AI", modelsURL: "https://docs.mistral.ai/models"),
        .init(id: "groq", title: "Groq", modelsURL: "https://console.groq.com/docs/models"),
        .init(
            id: "deepgram", title: "Deepgram",
            modelsURL: "https://developers.deepgram.com/docs/models-languages-overview"),
        .init(id: "elevenlabs", title: "ElevenLabs", modelsURL: "https://elevenlabs.io/docs/speech-to-text/overview"),
    ]

    init(id: String, title: String, defaultBaseURL: String? = nil, modelsURL: String) {
        self.id = id
        self.title = title
        self.defaultBaseURL = defaultBaseURL
        self.modelsURL = URL(string: modelsURL)
    }
}
