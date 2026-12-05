import Client
import UI

/// Which logo tile a provider or a model maker shows, as the old app chose it (`logoOf`, `MAKER_BRANDS`): its brand's
/// tile, this Mac's for on-device models, a server app's for a local server, else the generic AI tile.
public enum BrandLogo {
    static let onDeviceProvider = "on-device"
    static let localPrefix = "local:"
    static let generic = "ai"

    /// The brands that have a tile.
    static let brands: Set<String> = [
        "openai", "anthropic", "gemini", "openrouter", "mistral", "groq", "elevenlabs", "deepgram", "hex", "llamacpp",
        "ollama", "lmstudio", "vllm", "jan", "sglang", "gemma", "nvidia", "liquid", "qwen", "meta",
        "deepseek",
        "huggingface", "device-mac",
    ]

    /// A model maker's Hugging Face org → its brand.
    static let makers = [
        "google": "gemma", "nvidia": "nvidia", "liquidai": "liquid", "qwen": "qwen", "meta-llama": "meta",
        "deepseek-ai": "deepseek", "mistralai": "mistral", "openai": "openai", "huggingface": "huggingface",
    ]

    /// A provider's tile name.
    public static func provider(_ provider: String) -> String {
        if provider == onDeviceProvider { return "device-mac" }
        if provider.hasPrefix(localPrefix) { return generic }
        let brand = provider.lowercased()
        return brands.contains(brand) ? brand : generic
    }

    /// A model's tile: its maker's, while Model Icons gives one that has a tile, else its provider's logo (Rust's key),
    /// else the generic tile.
    public static func model(logo: String?, maker: String?) -> String {
        maker.flatMap { makers[$0.lowercased()] } ?? logo.flatMap { brands.contains($0) ? $0 : nil } ?? generic
    }

    /// A model maker's tile name.
    public static func maker(_ org: String) -> String {
        makers[org.lowercased()] ?? generic
    }
}

extension Glyph {
    /// A provider row's glyph: its logo tile, or the neutral server glyph for a server not named as an app.
    static func provider(logo: String?) -> Glyph {
        logo.map { .logo(BrandLogo.provider($0)) } ?? .symbol("server.rack")
    }
}
