import Client
import SwiftUI
import UI

/// What a meeting relates to: who and what it discussed, then the other meetings about them, then ones close in subject.
struct RelatedSection: View {
    let relations: MeetingRelations
    @Environment(\.openDestination) private var openDestination

    var body: some View {
        if !relations.isEmpty {
            VStack(alignment: .leading, spacing: Spacing.small) {
                SectionHeading(PeopleCopy.related, systemImage: PeopleCopy.symbol)
                if !relations.entities.isEmpty { chips }
                VStack(alignment: .leading, spacing: .zero) {
                    ForEach(relations.shared) {
                        link($0.meeting, $0.names.formatted(.list(type: .and, width: .narrow)))
                    }
                    ForEach(relations.similar) { link($0, PeopleCopy.similar) }
                }
            }
        }
    }

    private var chips: some View {
        FlowLayout {
            ForEach(relations.entities) { entity in
                Button {
                    openDestination(.entity(id: entity.id))
                } label: {
                    ContextChip(entity.name, systemImage: SessionSymbol.of(entity))
                }
                .buttonStyle(.plain)
            }
        }
    }

    /// Another meeting, why it is here under its title.
    private func link(_ meeting: MeetingRef, _ why: String) -> some View {
        Button {
            openDestination(.meeting(id: meeting.id))
        } label: {
            Row(meeting.title, detail: HighlightedText(text: why, ranges: []), systemImage: SessionSymbol.meeting) {
                Text(PeopleCopy.day(meeting.createdAt))
                    .font(Typography.figure)
                    .foregroundStyle(Palette.secondaryText)
            }
        }
        .buttonStyle(.plain)
    }
}

extension MeetingRelations {
    /// Nothing to show.
    var isEmpty: Bool { entities.isEmpty && shared.isEmpty && similar.isEmpty }
}
