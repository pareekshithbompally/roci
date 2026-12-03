import Client
import SwiftUI
import UI

/// The ⌘K palette: a search field over meetings and chats; Return or a click opens the result, Esc closes.
public struct SearchView: View {
    @Bindable private var model: SearchViewModel
    private let onOpen: (Destination) -> Void
    @Environment(\.dismiss) private var dismiss
    @FocusState private var focused: Bool

    public init(model: SearchViewModel, onOpen: @escaping (Destination) -> Void) {
        self.model = model
        self.onOpen = onOpen
    }

    public var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: Spacing.small) {
                Image(systemName: "magnifyingglass").foregroundStyle(Palette.secondaryText)
                TextField("Search meetings and chats", text: $model.query)
                    .textFieldStyle(.plain)
                    .font(Typography.prose)
                    .focused($focused)
                    .onSubmit { open(model.results.first) }
                if model.isSearching { ProgressView().controlSize(.small) }
            }
            .padding(Spacing.large)
            Divider()
            results
        }
        .frame(width: Layout.paletteWidth, height: Layout.paletteHeight)
        .onAppear { focused = true }
        .onExitCommand { dismiss() }
    }

    @ViewBuilder private var results: some View {
        if let failure = model.failure {
            ContentUnavailableView(failure.text, systemImage: "exclamationmark.magnifyingglass")
        } else if model.results.isEmpty {
            ContentUnavailableView(
                model.query.isEmpty ? String(localized: "Type to search") : String(localized: "No results"),
                systemImage: "magnifyingglass")
        } else {
            List(model.results, id: \.sourceId) { hit in
                Button {
                    open(hit)
                } label: {
                    VStack(alignment: .leading, spacing: Spacing.hairline) {
                        SidebarLabel(hit.title, systemImage: hit.sourceType == "meeting" ? "waveform" : "bubble.left")
                        Text(hit.excerpt)
                            .font(Typography.callout)
                            .foregroundStyle(Palette.secondaryText)
                            .lineLimit(2)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
            }
            .listStyle(.plain)
        }
    }

    private func open(_ hit: SessionHit?) {
        guard let hit, let destination = model.destination(of: hit) else { return }
        onOpen(destination)
    }
}
