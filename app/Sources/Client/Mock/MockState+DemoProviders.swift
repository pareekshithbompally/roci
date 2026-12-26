import Foundation

extension MockState {
    /// A provider in every state: on, off, failing, never set up, and a server of each kind.
    mutating func addDemoProviders(now: Date) {
        let checked = ConnectionCheck(ok: true, at: now, models: 12)
        providerSettings.providers = [
            ProviderSetting(
                provider: "openai", title: "OpenAI", saved: true, active: true, apiKey: "demo", status: .on,
                check: checked),
            ProviderSetting(
                provider: "anthropic", title: "Anthropic", saved: true, active: true, apiKey: "demo", status: .on),
            ProviderSetting(provider: "gemini", title: "Google Gemini", saved: true, apiKey: "demo", status: .off),
            ProviderSetting(
                provider: "mistral", title: "Mistral", saved: true, active: true, apiKey: "demo", status: .cantConnect,
                check: ConnectionCheck(ok: false, at: now, failure: .unauthorized)),
            ProviderSetting(provider: "groq", title: "Groq"),
        ]
        func server(
            _ id: String, _ title: String, app: String?, proven: Bool = true, saved: Bool = true, active: Bool = true,
            status: ProviderStatus = .on, check: ConnectionCheck? = nil
        ) -> ProviderSetting {
            ProviderSetting(
                provider: "local:\(id)", kind: .server, title: title, logo: app, host: id, serverApp: app,
                appIsProven: proven, saved: saved, active: active, baseUrl: "http://\(id)/v1", needsKey: false,
                status: status, check: check, models: [ProviderModel(id: "demo-model", name: "Demo Model")])
        }
        let studio = "http://studio.example:8080/v1"
        providerSettings.servers = [
            server("127.0.0.1:11434", "Ollama (Local)", app: "ollama", check: checked),
            server("127.0.0.1:9000", "127.0.0.1:9000", app: nil, proven: false, check: checked),
            server(
                "studio.example:8080", "llama.cpp", app: "llamacpp", status: .cantConnect,
                check: ConnectionCheck(ok: false, at: now, failure: .network(baseUrl: studio))),
            server("127.0.0.1:1234", "LM Studio", app: "lmstudio", saved: false, active: false, status: .notSetUp),
        ]
        providerSettings.serverApps = [
            ServerAppOption(id: "llamacpp", title: "llama.cpp", logo: "llamacpp"),
            ServerAppOption(id: "ollama", title: "Ollama", logo: "ollama"),
            ServerAppOption(id: "lmstudio", title: "LM Studio", logo: "lmstudio"),
        ]
    }
}
