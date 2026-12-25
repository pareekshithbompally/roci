import Client
import SwiftUI
import UI

/// A meeting's Related tab: who it is linked to, the other names it heard, then the meetings that relate to it.
struct RelatedTab: View {
    let model: MeetingViewModel
    /// The name whose details show.
    @State private var selection = ListSelection()
    /// The name being linked to someone in People.
    @State private var linking: EntityRef?
    @Environment(\.openDestination) private var openDestination

    var body: some View {
        content
            .sheet(item: $linking) { heard in
                EntityPicker(
                    title: PeopleCopy.whoIs(heard), action: PeopleCopy.link, kind: heard.entityType,
                    client: model.client
                ) { entity in
                    linking = nil
                    if let entity { Task { await model.link(heard, to: entity) } }
                }
            }
    }

    @ViewBuilder private var content: some View {
        if let relations = model.relations, relations.isEmpty, model.relationsFailure == nil {
            StillPage {
                EmptyState(
                    PeopleCopy.nothingRelated, systemImage: PeopleCopy.symbol, message: PeopleCopy.nothingRelatedYet)
            }
        } else {
            DestinationPage(
                failure: model.relationsFailure, isLoading: model.relations == nil && model.relationsFailure == nil
            ) {
                if let relations = model.relations { sections(relations) }
            }
        }
    }

    private func sections(_ relations: MeetingRelations) -> some View {
        VStack(alignment: .leading, spacing: Layout.sectionGap) {
            section(PeopleCopy.title, relations.entities, row: linked)
            section(PeopleCopy.alsoMentioned, relations.mentioned, row: mentioned)
            section(PeopleCopy.sharedMeetings, relations.shared) {
                link($0.meeting, why: $0.names.formatted(.list(type: .and, width: .narrow)))
            }
            section(PeopleCopy.similarMeetings, relations.similar) { link($0) }
        }
        .motion(Motion.standard, value: relations)
    }

    /// One group with its count; nothing when it has no rows.
    @ViewBuilder private func section<Item: Identifiable>(
        _ title: String, _ items: [Item], @ViewBuilder row: @escaping (Item) -> some View
    ) -> some View {
        if !items.isEmpty {
            PageSection(title, count: items.count) { ForEach(items, content: row) }
        }
    }

    /// One in People: a click opens its page; its menu also says it isn't who was meant.
    private func linked(_ entity: Entity) -> some View {
        DestinationLink(
            entity.name, context: PeopleCopy.kind(entity.entityType),
            when: PeopleCopy.meetingCount(entity.meetings), to: .entity(id: entity.id)
        ) { NameBadge(.of(entity), size: .row) }
        .contextMenu {
            ItemAction(SharedCopy.open, systemImage: "arrow.up.forward") { openDestination(.entity(id: entity.id)) }
            ItemAction(PeopleCopy.notThis(entity), systemImage: "minus.circle") {
                Task { await model.unlink(entity) }
            }
        }
    }

    /// A name that is in no one's card here: a click, ⓘ or its menu says who it is.
    private func mentioned(_ heard: EntityRef) -> some View {
        ItemRow(
            heard.name, context: PeopleCopy.kind(heard.entityType), isSelected: selection.detailsId == heard.id,
            details: RowDetails(
                isPresented: selection.details(of: heard.id) { selection.closeDetails($0) },
                toggle: { selection.toggleDetails(heard.id) }
            ) {
                DetailsPopover(title: heard.name, text: PeopleCopy.whyMentioned) { actions(heard) }
            }
        ) { NameBadge(.of(name: heard.name, entityType: heard.entityType), size: .row) }
        .onTapGesture { selection.toggleDetails(heard.id) }
        .contextMenu { actions(heard) }
        .accessibilityAddTraits(.isButton)
    }

    @ViewBuilder private func actions(_ heard: EntityRef) -> some View {
        ItemAction(PeopleCopy.linkTo, systemImage: "link") {
            selection.closeDetails(heard.id)
            linking = heard
        }
        ItemAction(PeopleCopy.addToPeople, systemImage: "plus") {
            selection.closeDetails(heard.id)
            Task { await model.link(heard, to: nil) }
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
    var isEmpty: Bool { entities.isEmpty && mentioned.isEmpty && shared.isEmpty && similar.isEmpty }
}

#Preview("Related", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
    let model = MeetingViewModel(client: MockClient.demo(), id: "meeting-standup")
    RelatedTab(model: model).task { await model.prepare() }
}
