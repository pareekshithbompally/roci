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
                        ToolbarItem(placement: .topBarTrailing) { ComputerMenu(model: model, computers: computers) }
                    }
                }
        }

        private var form: some View {
            Form {
                Section {
                    GlyphRow(
                        model.computer.name,
                        detail: PhoneCopy.presence(
                            isConnected: isConnected, lastConnected: model.computer.lastConnected),
                        glyph: .connection(isConnected: isConnected)
                    ) {
                        if isConnected { StateDot(Palette.success, label: SharedCopy.connected) }
                    }
                    ForEach(ConnectionRoute.allCases, id: \.self) { route in
                        GlyphRow(route.title, detail: route.detail, glyph: route.glyph) {
                            standing(of: route)
                        }
                    }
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

        /// Ready, or the way to make it so: a pairing always works at home.
        @ViewBuilder private func standing(of route: ConnectionRoute) -> some View {
            if route == .home || model.computer.worksAway == true {
                Text(ConnectionRoute.ready)
            } else {
                Button(PhoneCopy.setUp) { model.showsAwaySetup = true }.buttonStyle(.pill)
            }
        }

        private static let version =
            Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
    }

    /// What the app includes, each with its licence.
    private struct PhoneAcknowledgementsView: View {
        private let acknowledgements = Acknowledgements.bundled

        var body: some View {
            Page(title: String(localized: "Acknowledgements")) { list }
                .navigationBarTitleDisplayMode(.inline)
        }

        private var list: some View {
            List {
                ForEach(acknowledgements.groups) { group in
                    Section(group.title) {
                        ForEach(group.items) { item in
                            Link(destination: item.url) { LabeledContent(item.name, value: item.license) }
                        }
                    }
                }
            }
            .groupedCards()
        }
    }
#endif
