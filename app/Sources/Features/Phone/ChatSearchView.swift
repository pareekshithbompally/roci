#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// Search from Home: the chats whose title or words match, ready to type in.
    struct ChatSearchView: View {
        @Bindable var model: ChatSearchViewModel
        /// The field has the keyboard, from the start.
        @State private var isTyping = true

        var body: some View {
            Page(title: SharedCopy.search) { list }
                .searchable(text: $model.query, isPresented: $isTyping, prompt: PhoneCopy.searchChats)
        }

        private var list: some View {
            List {
                if case .failed(let message) = model.phase { FailureNote(message) }
                ForEach(model.hits) { hit in
                    NavigationLink(value: PhoneViewModel.Screen.chat(id: hit.id)) {
                        DatedRow(
                            hit.title, ranges: hit.titleRanges.map(\.bytes), excerpt: excerpt(hit),
                            when: SharedCopy.when(hit.at))
                    }
                }
                if model.phase != nil, model.paging.hasMore {
                    ProgressView().frame(maxWidth: .infinity).onAppear { model.paging.loadMore() }
                }
            }
            .groupedCards()
            .overlay { note }
        }

        @ViewBuilder private var note: some View {
            switch model.phase {
            case .firstLoad: ProgressView()
            case .noMatch: EmptyState(PhoneCopy.noChatsMatch, systemImage: "magnifyingglass")
            default: EmptyView()
            }
        }

        private func excerpt(_ hit: TextHit) -> DatedRow.Excerpt? {
            hit.excerpt.isEmpty ? nil : .init(hit.excerpt, ranges: hit.ranges.map(\.bytes))
        }
    }

    #Preview("Chat search") {
        NavigationStack { ChatSearchView(model: ChatSearchViewModel(client: MockClient())) }
    }
#endif
