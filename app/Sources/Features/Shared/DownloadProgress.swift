import SwiftUI
import UI

/// A download under way, in a settings row: how far it is (Preparing… until the size is known) and a stop button.
struct DownloadProgress: View {
    let name: String
    /// The fraction done; nil while preparing.
    let fraction: Double?
    let cancel: () async -> Void

    var body: some View {
        HStack(spacing: Spacing.xSmall) {
            Text(ModelWords.progress(fraction))
                .font(Typography.monospacedDigits)
                .foregroundStyle(Palette.secondaryText)
            IconButton("stop.circle", help: String(localized: "Cancel downloading \(name)")) {
                Task { await cancel() }
            }
        }
    }
}
