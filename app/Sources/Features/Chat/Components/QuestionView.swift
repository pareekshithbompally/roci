import Client
import SwiftUI
import UI

/// A question the user sent: a bubble on the right, at most `Layout.bubbleMaxShare` of the column, its meetings and
/// files as chips above it.
struct QuestionView: View {
    let turn: ChatTurn
    @Environment(\.openDestination) private var openDestination
    @State private var columnWidth: CGFloat = 0

    var body: some View {
        VStack(alignment: .trailing, spacing: Spacing.compact) {
            if !turn.mentionIds.isEmpty || !turn.files.isEmpty { chips }
            Text(turn.text)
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
                let chip = ContextChip(file.filename, systemImage: SessionSymbol.of(mediaType: file.mediaType))
                // A sent document is kept in Knowledge: its chip opens it there. An image stays the chat's.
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
}
