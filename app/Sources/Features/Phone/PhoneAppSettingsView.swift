#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// The iPhone's settings: the Mac it uses, the others to switch to, and about the app. The rest is set on the Mac.
    struct PhoneAppSettingsView: View {
        let model: PhoneViewModel
        @State private var confirmsRemoval = false

        var body: some View {
            Page(title: PhoneCopy.settings) { form.glyphRefresh { model.checkConnection() } }
                .toolbar {
                    if let computers = model.computers {
                        ToolbarItem(placement: .topBarTrailing) {
                            ComputerMenu(model: model, computers: computers) {
                                HStack(spacing: Spacing.xSmall) {
                                    Text(model.computer.name).lineLimit(1)
                                    Image(systemName: "chevron.up.chevron.down").imageScale(.small)
                                }
                            }
                        }
                    }
                }
        }

        private var form: some View {
            Form {
                Section {
                    GlyphRow(
                        model.computer.name,
                        detail: isConnected
                            ? AwayCopy.connected(isAway: model.away.facts.isInUse)
                            : PhoneCopy.presence(isConnected: false, lastConnected: model.computer.lastConnected),
                        glyph: .connection(isConnected: isConnected)
                    ) {
                        if isConnected { StateDot(Palette.success, label: SharedCopy.connected) }
                    }
                    away(model.away.standing)
                } footer: {
                    Text(PhoneCopy.mustBeAwake(appName: model.appName))
                }
                Section {
                    NavigationLink(value: PhoneViewModel.Screen.dictationSettings) {
                        GlyphRow(
                            PhoneSpeechCopy.title,
                            detail: model.speech.isSetUp ? PhoneSpeechCopy.ready : PhoneSpeechCopy.notSetUp,
                            glyph: .symbol(SessionSymbol.dictation))
                    }
                }
                Section {
                    link(AppLinks.privacyTitle, to: AppLinks.privacy)
                    link(AppLinks.supportTitle, to: AppLinks.support)
                }
                Section {
                    LabeledContent(String(localized: "Version"), value: Self.version)
                    NavigationLink(String(localized: "Acknowledgements")) { PhoneAcknowledgementsView() }
                }
                Section {
                    if let leave = model.leaveSample {
                        Button(PhoneCopy.leaveTheSample, action: leave)
                    } else {
                        Button(PhoneCopy.remove(model.computer.name), role: .destructive) { confirmsRemoval = true }
                            .foregroundStyle(Palette.failure)
                    }
                }
            }
            .groupedCards()
            .alert(PhoneCopy.removeQuestion(model.computer.name), isPresented: $confirmsRemoval) {
                Button(PhoneCopy.removeAction, role: .destructive) { model.computers?.onRemove() }
                Button(SharedCopy.cancel, role: .cancel) {}
            } message: {
                Text(PhoneCopy.removeNote(waiting: model.speech.waiting.count))
            }
        }

        /// A page on the web.
        @ViewBuilder private func link(_ title: String, to url: URL?) -> some View {
            if let url {
                Link(destination: url) {
                    LabeledContent(title) { Image(systemName: "arrow.up.right").accessibilityHidden(true) }
                }
            }
        }

        private var isConnected: Bool { model.connection == .connected }

        /// Set Up, or how it stands: both open the same sheet.
        @ViewBuilder private func away(_ standing: AwayViewModel.Standing) -> some View {
            switch standing {
            case .notSetUp, .failed:
                awayRow(standing) { Button(PhoneCopy.setUp, action: openAway).buttonStyle(.pill) }
            case .checking, .works, .inUse, .unknown:
                Button(action: openAway) {
                    awayRow(standing) {
                        HStack(spacing: Spacing.small) {
                            if standing == .works || standing == .inUse { DoneMark(AwayCopy.standing(standing)) }
                            OpensMark()
                        }
                    }
                    .contentShape(.rect)
                }
            }
        }

        private func awayRow<End: View>(
            _ standing: AwayViewModel.Standing, @ViewBuilder end: () -> End
        ) -> some View {
            GlyphRow(
                AwayCopy.title, detail: AwayCopy.standing(standing), glyph: .logo(TailscaleApp.logo), accessory: end)
        }

        private func openAway() { model.showsAwaySetup = true }

        private static let version =
            Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
    }
#endif
