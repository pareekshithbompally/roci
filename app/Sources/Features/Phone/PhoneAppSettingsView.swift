#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// The iPhone's settings: the Mac it uses, and about the app. The rest is set on the Mac.
    struct PhoneAppSettingsView: View {
        let model: PhoneViewModel
        let onUnpair: () -> Void
        @State private var confirmsUnpair = false
        @Environment(\.dismiss) private var dismiss

        var body: some View {
            NavigationStack {
                Page(title: PhoneCopy.settings) { form }
                    .navigationBarTitleDisplayMode(.inline)
                    .toolbar {
                        ToolbarItem(placement: .confirmationAction) {
                            Button(String(localized: "Done"), systemImage: "checkmark") { dismiss() }
                        }
                    }
            }
        }

        private var form: some View {
            Form {
                Section {
                    LabeledContent(model.computer.name, value: PhoneCopy.state(model.connection))
                    Button(PhoneCopy.unpair, role: .destructive) { confirmsUnpair = true }
                        .confirmationDialog(PhoneCopy.unpair, isPresented: $confirmsUnpair) {
                            Button(String(localized: "Unpair"), role: .destructive, action: onUnpair)
                        }
                } header: {
                    Text("Your Mac")
                } footer: {
                    Text(PhoneCopy.unpairNote)
                }
                Section(String(localized: "About")) {
                    LabeledContent(String(localized: "Version"), value: Self.version)
                    NavigationLink(String(localized: "Acknowledgements")) { PhoneAcknowledgementsView() }
                }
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
