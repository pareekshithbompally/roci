import Client
import Foundation

/// The app binary's entry. Coding agents launch it with the argument `mcp`: then it only relays their stdio to the
/// running app's MCP socket (docs/handoff/phase-2.md). Otherwise it is the app.
@main
enum AppMain {
    static func main() {
        if CommandLine.arguments.dropFirst().first == "mcp" {
            exit(runRelay())
        }
        #if DEBUG
            if CommandLine.arguments.contains("--dictation-lab") {
                MainActor.assumeIsolated { DictationLab.run() }
            }
        #endif
        MacApp.main()
    }

    /// Runs the relay on a background thread: it calls the app opener on its own thread, which must not be the main
    /// thread (ADR 0020). Returns the process's exit code.
    private static func runRelay() -> Int32 {
        guard let identity = AppIdentity.fromBundle() else {
            FileHandle.standardError.write(Data("mcp: this build has no identity values\n".utf8))
            return 1
        }
        let appData = identity.appData.path
        let outcome = RelayOutcome()
        let thread = Thread {
            do {
                try LocalClient.runMcpRelay(appData: appData, opener: WorkspaceAppOpener(bundleId: identity.bundleId))
            } catch {
                FileHandle.standardError.write(Data("mcp: \(error.localizedDescription)\n".utf8))
                outcome.code = 1
            }
            outcome.done.signal()
        }
        thread.start()
        outcome.done.wait()
        return outcome.code
    }
}

/// The relay thread's result, read after it signals.
private final class RelayOutcome: @unchecked Sendable {
    var code: Int32 = 0
    let done = DispatchSemaphore(value: 0)
}
