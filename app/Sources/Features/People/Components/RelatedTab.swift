import Client
import SwiftUI
import UI

/// A meeting's Related tab: who and what it discussed, the other meetings about them, then ones close in subject.
struct RelatedTab: View {
    /// Nil until read.
    let relations: MeetingRelations?
    let failure: String?

    var body: some View {
        if let relations, relations.isEmpty, failure == nil {
            StillPage {
                EmptyState(
                    PeopleCopy.nothingRelated, systemImage: PeopleCopy.symbol, message: PeopleCopy.nothingRelatedYet)
            }
        } else {
            DestinationPage(failure: failure, isLoading: relations == nil && failure == nil) {
                if let relations { sections(relations) }
            }
        }
    }

    private func sections(_ relations: MeetingRelations) -> some View {
        VStack(alignment: .leading, spacing: Layout.sectionGap) {
            section(PeopleCopy.title, relations.entities) { entity in
                DestinationLink(
                    entity.name, context: PeopleCopy.kind(entity.entityType),
                    when: PeopleCopy.meetingCount(entity.meetings), to: .entity(id: entity.id)
                ) { NameBadge(.of(entity), size: .row) }
            }
            section(PeopleCopy.sharedMeetings, relations.shared) {
                link($0.meeting, why: $0.names.formatted(.list(type: .and, width: .narrow)))
            }
            section(PeopleCopy.similarMeetings, relations.similar) { link($0) }
        }
    }

    /// One group with its count; nothing when it has no rows.
    @ViewBuilder private func section<Item: Identifiable>(
        _ title: String, _ items: [Item], @ViewBuilder row: @escaping (Item) -> some View
    ) -> some View {
        if !items.isEmpty {
            PageSection(title, count: items.count) { ForEach(items, content: row) }
        }
    }

    /// Another meeting, with what both discussed beside its title.
    private func link(_ meeting: MeetingRef, why: String? = nil) -> some View {
        DestinationLink(
            meeting.title, context: why, systemImage: SessionSymbol.meeting, when: SharedCopy.day(meeting.createdAt),
            to: .meeting(id: meeting.id))
    }
}

extension MeetingRelations {
    /// Nothing to show.
    var isEmpty: Bool { entities.isEmpty && shared.isEmpty && similar.isEmpty }
}

#Preview("Related", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
    RelatedTab(
        relations: MeetingRelations(
            entities: [Entity(id: "sam", name: "Sam Rivera", entityType: "person", meetings: 2)], shared: [],
            similar: []), failure: nil)
}
