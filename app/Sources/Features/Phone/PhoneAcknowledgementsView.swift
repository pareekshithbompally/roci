#if os(iOS)
    import SwiftUI
    import UI

    /// What the app includes; a tap opens the project's licence in a sheet.
    struct PhoneAcknowledgementsView: View {
        private let acknowledgements = Acknowledgements.bundled
        @State private var opened: Acknowledgements.Item?

        var body: some View {
            Page(title: String(localized: "Acknowledgements")) { list }
                .navigationBarTitleDisplayMode(.inline)
                .sheet(item: $opened) { item in BottomSheet(item.name) { licence(of: item) } }
        }

        private var list: some View {
            List {
                ForEach(acknowledgements.groups) { group in
                    Section {
                        ForEach(group.items) { item in
                            Button {
                                opened = item
                            } label: {
                                LabeledContent(item.name, value: item.license).contentShape(.rect)
                            }
                        }
                    } header: {
                        Text(group.title)
                    } footer: {
                        Text(group.description)
                    }
                }
            }
            .groupedCards()
        }

        private func licence(of item: Acknowledgements.Item) -> some View {
            ScrollView { AcknowledgementText(item: item).padding(Spacing.large) }
                .toolbar {
                    ToolbarItem(placement: .topBarLeading) {
                        Link(destination: item.url) {
                            Label(AcknowledgementText.openWebsite, systemImage: "safari")
                        }
                    }
                }
        }
    }

    #Preview("Acknowledgements") {
        NavigationStack { PhoneAcknowledgementsView() }
    }
#endif
