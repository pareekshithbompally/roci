import Client
import SwiftUI
import UI

/// A sent question: a bubble on the right, what it names as tokens in it, what it is about beside its words and its files as chips above it, 6 lines until Show more.
struct QuestionView: View {
    let turn: ChatTurn
    /// Each sent document's index state, and how far one being read has come, by its app path.
    var fileStates: [String: SourceState] = [:]
    var fileProgress = IndexProgress()

    var body: some View {
        BubbleLayout { QuestionBubble(turn: turn, fileStates: fileStates, fileProgress: fileProgress) }
    }
}

/// The question's bubble and chips, wherever they are laid out.
struct QuestionBubble: View {
    let turn: ChatTurn
    var fileStates: [String: SourceState] = [:]
    var fileProgress = IndexProgress()
    /// False while its words are still only words, over the composer.
    var hasGround = true
    @Environment(\.openDestination) private var openDestination

    var body: some View {
        VStack(alignment: .trailing, spacing: Spacing.compact) {
            if !turn.attached.isEmpty || !turn.uploads.isEmpty { chips.opacity(hasGround ? 1 : 0) }
            ExpandableText(turn.words) { token in
                ShownReference(token).flatMap(\.destination).map { page in { openDestination(page) } }
            }
            .font(Typography.prose)
            .lineSpacing(Typography.proseLineSpacing)
            .textSelection(.enabled)
            .padding(.horizontal, Spacing.large)
            .padding(.vertical, Spacing.medium)
            .background(Palette.bubble.opacity(hasGround ? 1 : 0), in: .rect(cornerRadius: Radius.bubble))
            .contextMenu { Button("Copy") { Clipboard.copy(turn.text) } }
        }
    }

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
