import Client
import SwiftUI
import UI

/// An MCP tool call waiting for permission: allow it once, always for its server, or deny it.
struct McpApprovalBanner: View {
    let request: McpApprovalRequest
    let waiting: Int
    let onAnswer: (McpDecision) -> Void

    var body: some View {
        GlassCard {
            VStack(alignment: .leading, spacing: Spacing.small) {
                Label(
                    String(localized: "Allow \(request.serverName) to run \(request.toolName)?"),
                    systemImage: "puzzlepiece.extension"
                )
                .font(Typography.heading)
                if !request.argsPreview.isEmpty {
                    // Everything the call would run, so nothing is allowed unseen.
                    CappedScroll(maxHeight: Layout.toolOutputMaxHeight) {
                        Text(request.argsPreview)
                            .font(Typography.caption.monospaced())
                            .foregroundStyle(Palette.secondaryText)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
                HStack {
                    if waiting > 0 {
                        Text("\(waiting) more waiting").font(Typography.caption).foregroundStyle(Palette.secondaryText)
                    }
                    Spacer()
                    Button("Deny", role: .cancel) { onAnswer(.deny) }
                    Button("Always Allow \(request.serverName)") { onAnswer(.allowAlways) }
                    Button("Allow Once") { onAnswer(.allow) }
                        .buttonStyle(.borderedProminent)
                        .keyboardShortcut(.defaultAction)
                }
            }
        }
    }
}
