import Client
import Foundation
import Observation

/// The running app's backend: started once at launch, shut down before quitting. `--mock` runs the app on
/// `MockClient` (UI tests and demos), so it never touches the user's data.
@Observable @MainActor
final class AppSession {
    enum State {
        case starting
        case ready(any BackendClient)
        case failed(ClientError)
    }

    private(set) var state: State = .starting
    let identity: AppIdentity

    init(identity: AppIdentity) {
        self.identity = identity
    }

    var client: (any BackendClient)? {
        if case .ready(let client) = state { client } else { nil }
    }

    func start() async {
        guard case .starting = state else { return }
        if ProcessInfo.processInfo.arguments.contains("--mock") {
            state = .ready(MockClient.demo())
            return
        }
        let bundle = Bundle.main
        let setup = BackendSetup(
            identity: identity,
            resources: bundle.resourceURL?.appending(path: "resources").path ?? "",
            llamaServer: bundle.url(forAuxiliaryExecutable: "llama-server-aarch64-apple-darwin")?.path,
            mcpCommand: bundle.executablePath)
        do {
            state = .ready(try await LocalClient.start(config: setup, platform: PlatformServices()))
        } catch let error as ClientError {
            state = .failed(error)
        } catch {
            state = .failed(ClientError(code: .internal, detail: String(describing: error)))
        }
    }

    func shutdown() async {
        await client?.shutdown()
    }
}
