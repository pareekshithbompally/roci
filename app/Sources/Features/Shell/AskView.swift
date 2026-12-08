import Client
import SwiftUI
import UI

/// A Knowledge file's Ask chat in its own window, one per file, on the chat page's ground
/// (docs/plans/knowledge-dictations-ui.md); the app's scene opens it by the file's path.
public struct AskView: View {
    /// The window group's identifier, for `openWindow(id:value:)`.
    public static let windowID = "ask"

    private let shell: ShellViewModel
    private let path: String
    /// The path looked up last; until it is, a missing file isn't said to be missing.
    @State private var lookedUp: String?

    public init(shell: ShellViewModel, path: String) {
        self.shell = shell
        self.path = path
    }

    public var body: some View {
        Page(title: KnowledgeCopy.askTitle(shell.knowledge.item(path: path)?.name ?? KnowledgeCopy.title)) {
            if let ask = shell.askModel(about: path) {
                ChatView(
                    model: ask, appName: shell.appName, showToolActivity: shell.showToolActivity,
                    recorder: shell.recorder, voice: shell.voice, openSettings: shell.openSettings
                ) {
                    Task { await shell.toggleRecording() }
                }
            } else if lookedUp == path {
                EmptyState(KnowledgeCopy.title, systemImage: SessionSymbol.document, message: KnowledgeCopy.missing)
            }
        }
        // A window brought back at launch finds its file first; Ask starts the chat once.
        .task(id: path) {
            await shell.knowledge.find(path: path)
            shell.startAsk(about: path)
            lookedUp = path
        }
        .environment(\.openDestination) { shell.open($0) }
        .environment(\.saveToKnowledge) { title, text in
            await shell.knowledge.saveToKnowledge(title: title, text: text)
        }
    }
}
