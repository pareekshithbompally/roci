#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// Away from Home: what has to be true for the Mac to work from anywhere, each step with its own live mark.
    struct AwaySetupView: View {
        let model: AwayViewModel
        let appName: String
        let computer: String
        @Environment(\.openURL) private var openURL

        private var works: Bool { model.reached == .done }

        var body: some View {
            List {
                Section {
                    onComputer
                    onPhone
                    reached
                } header: {
                    SheetHeader(
                        works ? AwayCopy.works : AwayCopy.headline(appName: appName),
                        detail: works ? AwayCopy.switches(appName: appName) : AwayCopy.what,
                        glyph: .logo(TailscaleApp.logo)
                    )
                }
            }
            .groupedCards()
            .motion(Motion.standard, value: model.reached)
        }

        private var onComputer: some View {
            GlyphRow(
                AwayCopy.onDevice(computer),
                detail: model.onComputer == .done ? AwayCopy.on : AwayCopy.openOnMac(appName: appName),
                glyph: .step(model.onComputer))
        }

        private var onPhone: some View {
            GlyphRow(
                AwayCopy.onThisPhone, detail: model.onPhone == .done ? AwayCopy.on : AwayCopy.getIt,
                glyph: .step(model.onPhone)
            ) {
                if model.onPhone != .done, let url = TailscaleApp.phoneDownload {
                    Button(SharedCopy.get) { openURL(url) }
                        .buttonStyle(.pill)
                        .accessibilityLabel(TailscaleApp.getTitle)
                }
            }
        }

        private var reached: some View {
            GlyphRow(
                AwayCopy.reach(computer, state: model.reached), detail: AwayCopy.reachDetail(model.standing),
                glyph: .step(model.reached)
            ) {
                if model.reached == .failed {
                    Button(SharedCopy.tryAgain, action: model.tryNow).buttonStyle(.pill)
                }
            }
        }
    }

    #Preview("Away setup") {
        BottomSheet(AwayCopy.title) {
            AwaySetupView(model: AwayViewModel(link: MockComputerLink()), appName: "App", computer: "Studio Mac")
        }
    }
#endif
