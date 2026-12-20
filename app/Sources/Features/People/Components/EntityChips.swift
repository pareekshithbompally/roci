import Client
import SwiftUI
import UI

/// People, organizations and projects as chips, each opening its page (a meeting's Related, the Overview's Most Discussed).
struct EntityChips: View {
    let entities: [Entity]
    @Environment(\.openDestination) private var openDestination

    var body: some View {
        FlowLayout {
            ForEach(entities) { entity in
                Button {
                    openDestination(.entity(id: entity.id))
                } label: {
                    ContextChip(entity.name, systemImage: SessionSymbol.of(entity))
                }
                .buttonStyle(.plain)
            }
        }
    }
}
