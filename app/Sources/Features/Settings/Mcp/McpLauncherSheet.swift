#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// How to install the program a server needs, then try the server again.
    struct McpLauncherSheet: View {
        let model: McpViewModel
        let missing: MissingLauncher
        @State private var busy = false
        @State private var retrying: Task<Void, Never>?
        @State private var failure: String?

        private var launcher: McpLauncher { missing.launcher }

        var body: some View {
            FormSheet(
                String(localized: "\(missing.server) needs \(launcher.tool)"), action: String(localized: "Try Again"),
                busyAction: String(localized: "Connecting…"), isBusy: busy, failure: failure,
                onCancel: { model.missing = nil }, onSubmit: retry
            ) {
                Text(guidance)
                    .foregroundStyle(Palette.secondaryText)
                    .fixedSize(horizontal: false, vertical: true)
                if let install = launcher.install {
                    SettingsSection {
                        SettingsRow(install) { CopyButton(install, help: String(localized: "Copy command")) }
                    }
                }
                if let page = launcher.page {
                    Link(String(localized: "How to install \(launcher.tool)"), destination: page).buttonStyle(.textLink)
                }
            }
            .onDisappear { retrying?.cancel() }
        }

        private var guidance: String {
            launcher.install == nil
                ? String(
                    localized:
                        "\(missing.server) runs on this Mac with \(launcher.tool), which isn't installed. Install it, then click Try Again."
                )
                : String(
                    localized:
                        "\(missing.server) runs on this Mac with \(launcher.tool), which isn't installed. Run this in Terminal, then click Try Again."
                )
        }

        /// Starting it closes the sheet; still missing, the sheet stays and says so.
        private func retry() {
            busy = true
            failure = nil
            retrying = Task {
                await model.setActive(missing.server, on: true)
                busy = false
                if model.missing != nil {
                    failure = model.saving.failure ?? String(localized: "\(launcher.tool) still isn't installed.")
                }
            }
        }
    }
#endif
