#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// The iPhone's settings: the Mac it uses, and about the app. The rest is set on the Mac.
    struct PhoneAppSettingsView: View {
        let model: PhoneViewModel
        @State private var confirmsUnpair = false

        var body: some View {
            Page(title: PhoneCopy.settings) { form.glyphRefresh { model.checkConnection() } }
        }

        private var form: some View {
            Form {
                Section(String(localized: "Your Mac")) {
                    GlyphRow(
                        model.computer.name,
                        detail: PhoneCopy.presence(
                            isConnected: isConnected, lastConnected: model.computer.lastConnected),
                        glyph: .connection(isConnected: isConnected))
                }
                Section {
                    NavigationLink(value: PhoneViewModel.Screen.dictationSettings) {
                        GlyphRow(
                            PhoneSpeechCopy.title,
                            detail: model.speech.isSetUp ? PhoneSpeechCopy.ready : PhoneSpeechCopy.finishSetup,
                            glyph: .symbol(SessionSymbol.dictation))
                    }
                }
                Section {
                    ForEach(ConnectionRoute.allCases, id: \.self) { route in
                        GlyphRow(route.title, detail: route.detail, glyph: route.glyph) { standing(of: route) }
                    }
                } header: {
                    Text("How it connects")
                } footer: {
                    Text(PhoneCopy.mustBeAwake(appName: model.appName))
                }
                Section(String(localized: "About")) {
                    LabeledContent(String(localized: "Version"), value: Self.version)
                    NavigationLink(String(localized: "Acknowledgements")) { PhoneAcknowledgementsView() }
                }
                Section {
                    Button(PhoneCopy.unpair, role: .destructive) { confirmsUnpair = true }
                        .confirmationDialog(PhoneCopy.unpair, isPresented: $confirmsUnpair) {
                            Button(String(localized: "Unpair"), role: .destructive, action: model.unpair)
                        }
                } footer: {
                    Text(PhoneCopy.unpairNote)
                }
            }
        }

        private var isConnected: Bool { model.connection == .connected }

        /// Ready, or the way to make it so: a pairing always works at home.
        @ViewBuilder private func standing(of route: ConnectionRoute) -> some View {
            if route == .home || model.computer.worksAway == true {
                Text(ConnectionRoute.ready)
            } else {
                Button(PhoneCopy.setUp) { model.showsAwaySetup = true }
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
        }
    }
#endif
