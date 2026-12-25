import Bindings
import Client

extension ClientError {
    init(_ error: ApiError) {
        switch error {
        case .Failed(let code, let message, let recovery):
            self.init(rawCode: code, detail: message, meaning: recovery.map(RecoveryMeaning.init))
        }
    }

    /// Runs a backend call, turning its `ApiError` into `ClientError`.
    static func mapping<T>(_ call: () async throws -> T) async throws(ClientError) -> T {
        do {
            return try await call()
        } catch let error as ApiError {
            throw ClientError(error)
        } catch let error as ClientError {
            throw error
        } catch {
            throw ClientError(code: .internal, detail: String(describing: error))
        }
    }

    static func mapping<T>(_ call: () throws -> T) throws(ClientError) -> T {
        do {
            return try call()
        } catch let error as ApiError {
            throw ClientError(error)
        } catch {
            throw ClientError(code: .internal, detail: String(describing: error))
        }
    }
}

extension RecoveryMeaning {
    init(_ value: Bindings.Recovery) {
        switch value {
        case .addApiKey(let provider): self = .addApiKey(provider: provider)
        case .chooseModel(let job): self = .chooseModel(job: ModelChoiceJob(job))
        case .chooseLanguages: self = .chooseLanguages
        case .enableIntegration(let kind): self = .enableIntegration(kind: IntegrationKind(kind))
        case .retry: self = .retry
        case .downloadAgain: self = .downloadAgain
        case .allowKeychain: self = .allowKeychain
        }
    }
}
