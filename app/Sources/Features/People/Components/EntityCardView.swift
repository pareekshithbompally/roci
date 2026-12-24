import Client
import SwiftUI
import UI

/// A person, organization or project's card: when it last came up, the one thing to know, and its counts.
struct EntityCardView: View {
    let card: EntityCard
    let isSelected: Bool
    /// Ticks the to-do it shows.
    let onDone: (TodoItem) -> Void

    var body: some View {
        ItemCard(
            card.entity.name, detail: PeopleCopy.detail(card), badge: .of(card.entity),
            count: PeopleCopy.meetingCount(card.entity.meetings),
            fact: card.openTodos > 0 ? PeopleCopy.todoCount(card.openTodos) : nil,
            late: card.lateTodos > 0 ? PeopleCopy.late(card.lateTodos) : nil, isSelected: isSelected
        ) { line }
    }

    @ViewBuilder private var line: some View {
        switch card.line {
        case .todo(let todo):
            HStack(alignment: .firstTextBaseline, spacing: Spacing.xSmall) {
                CheckCircle(isOn: todo.completed, label: TodosCopy.done) { onDone(todo) }
                Text(todo.text).foregroundStyle(Palette.primaryText)
            }
        case .fact(let fact): Text(fact)
        case .relation(let relation): Text(PeopleCopy.connection(relation, of: card.entity))
        case nil: EmptyView()
        }
    }
}

extension NameBadge.Mark {
    static func of(_ entity: Entity) -> Self { of(name: entity.name, entityType: entity.entityType) }

    static func of(name: String, entityType: String) -> Self {
        entityType == PeopleShow.person.rawValue ? .person(name) : .symbol(SessionSymbol.of(entityType: entityType))
    }
}

#Preview("Entity cards", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    CardGrid {
        EntityCardView(
            card: EntityCard(
                entity: Entity(id: "sam", name: "Sam Rivera", entityType: "person", meetings: 2), prominent: true,
                line: .fact("Prefers Slack over email."), openTodos: 2, lateTodos: 1),
            isSelected: false, onDone: { _ in })
    }
    .padding(Layout.sectionGap)
    .background(Palette.page)
}
