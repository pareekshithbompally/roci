import Client
import SwiftUI
import UI

/// The main window: sidebar of destinations and history, and the selected screen.
public struct ShellView: View {
    private let client: any BackendClient
    private let appName: String

    public init(client: any BackendClient, appName: String) {
        self.client = client
        self.appName = appName
    }

    public var body: some View {
        NavigationSplitView {
            List {
                Label("Chat", systemImage: "bubble.left.and.text.bubble.right")
            }
            .navigationSplitViewColumnWidth(min: 200, ideal: 240)
        } detail: {
            ContentUnavailableView(appName, systemImage: "sparkles")
        }
    }
}
