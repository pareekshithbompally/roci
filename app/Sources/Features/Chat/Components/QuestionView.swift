import Client
import SwiftUI
import UI

/// A sent question: a bubble on the right, its meetings and files as chips above it, 6 lines until Show more.
struct QuestionView: View {
    let turn: ChatTurn
    /// Each sent document's index state, and how far one being read has come, by its app path.
    var fileStates: [String: SourceState] = [:]
    var fileProgress = IndexProgress()
    @Environment(\.openDestination) private var openDestination
    @State private var columnWidth: CGFloat = 0

    var body: some View {
        VStack(alignment: .trailing, spacing: Spacing.compact) {
            if !turn.mentionIds.isEmpty || !turn.files.isEmpty { chips }
            ExpandableText(turn.text)
                .font(Typography.prose)
                .lineSpacing(Typography.proseLineSpacing)
                .textSelection(.enabled)
                .padding(.horizontal, Spacing.large)
                .padding(.vertical, Spacing.medium)
                .background(Palette.bubble, in: .rect(cornerRadius: Radius.bubble))
                .contextMenu { Button("Copy") { Clipboard.copy(turn.text) } }
        }
        .frame(maxWidth: columnWidth > 0 ? columnWidth * Layout.bubbleMaxShare : .infinity, alignment: .trailing)
        .frame(maxWidth: .infinity, alignment: .trailing)
        .onGeometryChange(for: CGFloat.self) {
            $0.size.width
        } action: {
            columnWidth = $0
        }
    }

    private var chips: some View {
        HStack(spacing: Spacing.compact) {
            ForEach(turn.mentionIds, id: \.self) { id in
                if let meeting = turn.mentions.first(where: { $0.id == id }) {
                    ContextChip(meeting.title, systemImage: SessionSymbol.meeting)
                } else {
                    ContextChip(String(localized: "Removed meeting"), systemImage: "waveform.slash")
                }
            }
            ForEach(turn.files, id: \.path) { file in
                let chip = ContextChip(
                    file.filename, systemImage: SessionSymbol.of(mediaType: file.mediaType), status: status(of: file))
                // A sent document opens on its own page (Knowledge's, or the chat's own); an image stays in the chat.
                if file.isImage {
                    chip
                } else {
                    Button {
                        openDestination(.document(path: file.path, page: nil))
                    } label: {
                        chip
                    }
                    .buttonStyle(.plain)
                }
            }
        }
    }

    /// A document still being read, or one that couldn't be, on its chip; nothing once it can be searched.
    private func status(of file: AttachedFile) -> ContextChip.Status? {
        let fraction = fileProgress.fraction(of: file.path)
        return switch fileStates[file.path] {
        case .pending: .working(SharedCopy.indexing(fraction), fraction: fraction)
        case .failed: .failed(SharedCopy.unreadable)
        case .ready, nil: nil
        }
    }
}
