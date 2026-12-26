import Client
import SwiftUI
import UI

/// A sent question: a bubble on the right, what it names as tokens in it, what it is about beside its words and its files as chips above it, 6 lines until Show more.
struct QuestionView: View {
    let turn: ChatTurn
    /// Still being heard, these words of it on show before; nil once it is said.
    var given: String?
    /// How much of the column the bubble may take.
    var share = Layout.bubbleMaxShare
    /// Each sent document's index state, and how far one being read has come, by its app path.
    var fileStates: [String: SourceState] = [:]
    var fileProgress = IndexProgress()
    /// The widest a line being heard may be, measured.
    @State private var room: CGFloat = .zero
    @Environment(\.openDestination) private var openDestination
    #if os(iOS)
        @State private var isSelecting = false
    #endif

    var body: some View {
        BubbleLayout(share: share) { bubble }
            .onGeometryChange(for: CGFloat.self) {
                given == nil ? .zero : $0.size.width * share - 2 * Spacing.large
            } action: {
                if given != nil { room = $0 }
            }
    }

    private var bubble: some View {
        VStack(alignment: .trailing, spacing: Spacing.compact) {
            if !turn.attached.isEmpty || !turn.uploads.isEmpty { chips }
            words
                .font(Typography.prose)
                .lineSpacing(Typography.proseLineSpacing)
                #if os(macOS)
                    .textSelection(.enabled)
                #endif
                .padding(.horizontal, Spacing.large)
                .padding(.vertical, Spacing.medium)
                .background(Palette.bubble, in: .rect(cornerRadius: Radius.bubble))
                // A new line comes up with the bubble's edge, never past it.
                .clipShape(.rect(cornerRadius: Radius.bubble))
                #if os(macOS)
                    .contextMenu { Button("Copy") { Clipboard.copy(turn.text) } }
                #else
                    // Held, the bubble lifts out alone, with the system's own tap.
                    .contentShape(.contextMenuPreview, .rect(cornerRadius: Radius.bubble))
                    .contextMenu { heldActions }
                    .bottomSheet(String(localized: "Select Text"), isPresented: $isSelecting) { WholeText(turn.text) }
                #endif
        }
    }

    /// Heard, the words widen the bubble, then add lines to it; said, they stand where they stood.
    private var words: some View {
        // One bubble round both.
        ZStack(alignment: .topLeading) {
            if let given {
                HeardWords(turn.text, given: given, room: room).transition(.opacity)
            } else {
                ExpandableText(turn.words) { token in
                    ShownReference(token).flatMap(\.destination).map { page in { openDestination(page) } }
                }
                .transition(.opacity)
            }
        }
    }

    #if os(iOS)
        /// What holding the message offers.
        @ViewBuilder private var heldActions: some View {
            Button(String(localized: "Copy"), systemImage: CopyButton.symbol) { Clipboard.copy(turn.text) }
            Button(String(localized: "Select Text"), systemImage: "selection.pin.in.out") { isSelecting = true }
            ShareLink(item: turn.text)
        }
    #endif

    private var chips: some View {
        HStack(spacing: Spacing.compact) {
            ForEach(turn.attached) { item in
                chip(item.title, symbol: item.symbol, path: item.sent.reference.id, opens: item.destination)
                    .help(item.isDeleted ? String(localized: "Deleted") : item.title)
            }
            ForEach(turn.uploads, id: \.path) { file in
                // A sent document opens on its own page (Knowledge's, or the chat's own); an image stays in the chat.
                chip(
                    file.filename, symbol: SessionSymbol.of(mediaType: file.mediaType), path: file.path,
                    opens: file.isImage ? nil : .document(path: file.path))
            }
        }
    }

    @ViewBuilder private func chip(_ title: String, symbol: String, path: String, opens: Destination?) -> some View {
        let chip = ContextChip(title, systemImage: symbol, status: status(of: path))
        if let opens {
            Button {
                openDestination(opens)
            } label: {
                chip
            }
            .buttonStyle(.plain)
        } else {
            chip
        }
    }

    /// A document still being read, or one that couldn't be, on its chip; nothing once it can be searched.
    private func status(of path: String) -> ContextChip.Status? {
        let fraction = fileProgress.fraction(of: path)
        return switch fileStates[path] {
        case .pending: .working(SharedCopy.indexing(fraction), fraction: fraction)
        case .failed: .failed(SharedCopy.unreadable)
        case .ready, nil: nil
        }
    }
}
