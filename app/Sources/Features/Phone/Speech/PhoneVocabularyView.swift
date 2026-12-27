#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// Custom Vocabulary: the Mac's own list. It is read any time; a change needs the Mac.
    struct PhoneVocabularyView: View {
        let phone: PhoneViewModel
        @State private var editing: TermSheet.Target?
        @State private var deleting: VocabularyTerm?

        private var model: PersonalizationViewModel { phone.personalization }

        var body: some View {
            Page(title: PhoneSpeechCopy.vocabulary) { list }
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    Button(PersonalizationWords.addTerm, systemImage: "plus") {
                        phone.changeOnComputer { editing = .new }
                    }
                }
                .sheet(item: $editing) { target in
                    TermSheet(change: model.change, target: target) { editing = nil }
                }
                .deleteConfirmation(
                    $deleting, title: PersonalizationWords.deleteTerm,
                    message: { _ in PersonalizationWords.deleteTermNote }
                ) { term in Task { await model.change(.deleteTerm(term.term)) } }
                .connectionNotice(phone)
        }

        private var list: some View {
            List {
                if let failure = model.saving.failure { FailureNote(failure) }
                Section {
                    ForEach(model.settings.vocabulary) { term in row(term) }
                } footer: {
                    if !model.settings.vocabulary.isEmpty { Text(PhoneSpeechCopy.vocabularyNote) }
                }
            }
            .groupedCards()
            .overlay {
                if model.settings.vocabulary.isEmpty {
                    EmptyState(
                        PhoneSpeechCopy.vocabulary, systemImage: "character.book.closed",
                        message: PhoneSpeechCopy.noTerms)
                }
            }
        }

        private func row(_ term: VocabularyTerm) -> some View {
            Button {
                phone.changeOnComputer { editing = .edit(term) }
            } label: {
                LabeledContent {
                } label: {
                    Text(term.term)
                    if !term.soundsLike.isEmpty { Text(term.soundsLike.joined(separator: ", ")) }
                }
                .contentShape(.rect)
            }
            .swipeActions {
                SwipeButton(SharedCopy.delete, systemImage: "trash", look: .delete) {
                    phone.changeOnComputer { deleting = term }
                }
            }
        }
    }
#endif
