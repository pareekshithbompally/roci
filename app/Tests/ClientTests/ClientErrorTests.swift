import Bindings
import Testing

@testable import Client
@testable import BackendClients

@Suite struct ClientErrorTests {
    @Test(arguments: ErrorCode.allCases.filter { $0 != .unknown })
    func everyBackendCodeIsKnown(code: ErrorCode) {
        #expect(ClientError(rawCode: code.rawValue, detail: "").code == code)
    }

    @Test func anUnknownCodeIsAGenericFailure() {
        let error = ClientError(rawCode: "something_new", detail: "x")
        #expect(error.code == .unknown)
        #expect(error.isBug)
        #expect(error.recovery == .none)
    }

    @Test func apiErrorKeepsItsCodeAndMessage() {
        let error = ClientError(ApiError.Failed(code: "network", message: "connect refused", recovery: .retry))
        #expect(error.code == .network)
        #expect(error.detail == "connect refused")
        #expect(error.recovery == .retry)
    }

    /// The pane comes from Rust's recovery, never from the message's words.
    @Test func setupRequiredOpensThePaneRustNames() {
        let key = ClientError(
            ApiError.Failed(code: "setup_required", message: "choose a model", recovery: .addApiKey(provider: "openai"))
        )
        #expect(key.recovery == .openSettings(.providers))
        let hex = ClientError(
            ApiError.Failed(code: "setup_required", message: "add a key", recovery: .enableIntegration(kind: .hex)))
        #expect(hex.recovery == .openSettings(.integrations))
        let languages = ClientError(
            ApiError.Failed(code: "setup_required", message: "choose languages", recovery: .chooseLanguages))
        #expect(languages.recovery == .openSettings(.personalization))
        #expect(ClientError(code: .setupRequired, detail: "add a key").recovery == .openSettings(.defaultModels))
    }

    @Test func recoveriesFollowTheHandoff() {
        #expect(ClientError(code: .unauthorized, detail: "").recovery == .openSettings(.providers))
        #expect(ClientError(code: .provider, detail: "").recovery == .retry)
        #expect(ClientError(code: .invalidOutput, detail: "").recovery == .retry)
        #expect(ClientError(code: .checksumMismatch, detail: "").recovery == .downloadAgain)
        #expect(ClientError(code: .keychain, detail: "").recovery == .allowKeychain)
        #expect(ClientError(code: .mcp, detail: "").recovery == .openSettings(.mcp))
        #expect(ClientError(code: .cancelled, detail: "").isCancellation)
    }

    /// Only the provider's own reason shows as it wrote it; any other detail stays in the log.
    @Test(arguments: ErrorCode.allCases)
    func everyCodeHasASentence(code: ErrorCode) {
        let showsDetail = [.provider, .rateLimited].contains(code)
        #expect(ClientError(code: code, detail: "raw backend text").text.contains("raw backend text") == showsDetail)
        #expect(!ClientError(code: code, detail: "").text.isEmpty)
    }
}
