import Client

extension BackendClient {
    /// The speech model a dictation or recording starting now runs on (Default Models › Transcription), as its badge
    /// credits it; nil when none is chosen.
    func chosenSpeechModel() async -> ModelCredit? {
        guard let chosen = try? await getDefaultModels().transcription,
            let option = try? await listSpeechModels().first(where: {
                $0.provider == chosen.provider && $0.model == chosen.model
            })
        else { return nil }
        return ModelCredit(
            provider: option.provider, providerTitle: option.providerTitle, model: option.model, label: option.label,
            logo: option.logo, maker: option.maker)
    }
}
