import Client
import SwiftUI
import UI

/// What a meeting relates to: who and what it discussed, then the other meetings about them, then ones close in subject.
struct RelatedSection: View {
    let relations: MeetingRelations

    var body: some View {
        if !relations.isEmpty {
            VStack(alignment: .leading, spacing: Spacing.small) {
                SectionHeading(PeopleCopy.related, systemImage: PeopleCopy.symbol)
                if !relations.entities.isEmpty { EntityChips(entities: relations.entities) }
                VStack(alignment: .leading, spacing: .zero) {
                    ForEach(relations.shared) {
                        link($0.meeting, $0.names.formatted(.list(type: .and, width: .narrow)))
                    }
                    ForEach(relations.similar) { link($0, PeopleCopy.similar) }
                }
            }
        }
    }

    /// Another meeting, why it is here under its title.
    private func link(_ meeting: MeetingRef, _ why: String) -> some View {
        DestinationLink(meeting.title, detail: why, systemImage: SessionSymbol.meeting, to: .meeting(id: meeting.id)) {
            Text(PeopleCopy.day(meeting.createdAt))
        }
    }
}

extension MeetingRelations {
    /// Nothing to show.
    var isEmpty: Bool { entities.isEmpty && shared.isEmpty && similar.isEmpty }
}
