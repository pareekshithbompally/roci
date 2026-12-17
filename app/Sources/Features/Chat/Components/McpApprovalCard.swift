import Client
import SwiftUI
import UI

/// An MCP tool call waiting for permission, over the composer: allow it once, always for its server, or deny it.
struct McpApprovalCard: View {
    let request: McpApprovalRequest
    let waiting: Int
    let onAnswer: (McpDecision) -> Void

    var body: some View {
        ActionCard(
            String(localized: "Allow \(request.serverName) to run \(request.toolName)?"),
            glyph: .symbol(ToolCallTitle.mcpSymbol), place: .composer(waiting: waiting),
            rows: {
                if !request.argsPreview.isEmpty {
                    // Everything the call would run, so nothing is allowed unseen.
                    CappedScroll(maxHeight: Layout.toolOutputMaxHeight) {
                        Text(request.argsPreview)
                            .font(Typography.caption.monospaced())
                            .foregroundStyle(Palette.secondaryText)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
            },
            choices: {
                Button(String(localized: "Deny"), role: .cancel) { onAnswer(.deny) }
                Button(String(localized: "Always Allow \(request.serverName)")) { onAnswer(.allowAlways) }
                Button(String(localized: "Allow Once")) { onAnswer(.allow) }
                    .buttonStyle(.borderedProminent)
                    .keyboardShortcut(.defaultAction)
            })
    }
}
