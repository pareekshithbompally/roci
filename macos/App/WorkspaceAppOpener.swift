import AppKit
import Client

/// Opens the app by its bundle id, in the background, for the MCP relay.
final class WorkspaceAppOpener: AppOpener {
    private let bundleId: String

    init(bundleId: String) {
        self.bundleId = bundleId
    }

    func openApp() throws {
        guard let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: bundleId) else {
            throw PlatformFailure.unavailable("the app isn't installed")
        }
        let configuration = NSWorkspace.OpenConfiguration()
        configuration.activates = false
        NSWorkspace.shared.openApplication(at: url, configuration: configuration)
    }
}
