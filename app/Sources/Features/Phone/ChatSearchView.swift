#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// Search from Home: the chats whose title or words match, ready to type in.
    struct ChatSearchView: View {
        @Bindable var model: ChatSearchViewModel
        let isAway: Bool
        /// The field has the keyboard, from the start.
        @State private var isTyping = true

        var body: some View {
            Page(title: SharedCopy.search) { list }
                .searchable(text: $model.query, isPresented: $isTyping, prompt: PhoneCopy.searchChats)
        }

        private var list: some View {
            List {
                ForEach(lacksHits ? [] : model.hits) { hit in
                    NavigationLink(value: PhoneViewModel.Screen.chat(id: hit.id)) {
                        DatedRow(
                            hit.title, ranges: hit.titleRanges.map(\.bytes), excerpt: excerpt(hit),
                            when: SharedCopy.when(hit.at))
                    }
                }
                if model.phase != nil, !lacksHits, model.paging.hasMore {
                    ProgressView().frame(maxWidth: .infinity).onAppear { model.paging.loadMore() }
                }
            }
            .groupedCards()
            .overlay {
                SearchNote(
                    phase: model.phase, isAway: isAway, noMatch: PhoneCopy.noChatsMatch, onTryAgain: model.refresh)
            }
        }

        private var lacksHits: Bool { model.phase?.lacksHits(isAway: isAway) == true }

        private func excerpt(_ hit: TextHit) -> DatedRow.Excerpt? {
            hit.excerpt.isEmpty ? nil : .init(hit.excerpt, ranges: hit.ranges.map(\.bytes))
        }
    }

    #Preview("Chat search") {
        NavigationStack { ChatSearchView(model: ChatSearchViewModel(client: MockClient()), isAway: false) }
    }
#endif
