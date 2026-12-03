import Bindings
import Testing

@testable import Client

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
        let error = ClientError(ApiError.Failed(code: "network", message: "connect refused"))
        #expect(error.code == .network)
        #expect(error.detail == "connect refused")
        #expect(error.recovery == .retry)
    }

    @Test func setupRequiredOpensTheRightPane() {
        #expect(
            ClientError(code: .setupRequired, detail: "Choose a speech model in Settings › Default Models.").recovery
                == .openSettings(.defaultModels))
        #expect(ClientError(code: .setupRequired, detail: "add a key").recovery == .openSettings(.providers))
        #expect(
            ClientError(code: .setupRequired, detail: "Hex isn't running or has no downloaded model.").recovery
                == .openSettings(.integrations))
        #expect(ClientError(code: .setupRequired, detail: "").isSetupPrompt)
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

    @Test(arguments: ErrorCode.allCases)
    func everyCodeHasASentence(code: ErrorCode) {
        #expect(!ClientError(code: code, detail: "raw backend text").text.contains("raw backend text"))
        #expect(!ClientError(code: code, detail: "").text.isEmpty)
    }
}
