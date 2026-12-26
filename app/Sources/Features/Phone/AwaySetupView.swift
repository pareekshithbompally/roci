#if os(iOS)
    import SwiftUI
    import UI

    /// How to reach the Mac from anywhere: the app that does it, then what to do, in order.
    struct AwaySetupView: View {
        let appName: String
        @Environment(\.openURL) private var openURL

        var body: some View {
            List {
                Section {
                    GlyphRow(TailscaleApp.name, detail: PhoneCopy.awayMessage, glyph: .logo(TailscaleApp.logo)) {
                        Button(SharedCopy.get) { if let url = TailscaleApp.phoneDownload { openURL(url) } }
                            .buttonStyle(.pill)
                            .accessibilityLabel(TailscaleApp.getTitle)
                    }
                }
                Section(PhoneCopy.then) {
                    ForEach(Array(PhoneCopy.awaySteps(appName: appName).enumerated()), id: \.offset) { index, step in
                        GlyphRow(step.title, detail: step.detail, glyph: .number(index + 1))
                    }
                }
            }
            .groupedCards()
        }
    }

    #Preview("Away setup") {
        BottomSheet(PhoneCopy.awayTitle(appName: "App")) { AwaySetupView(appName: "App") }
    }
#endif
