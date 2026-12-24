import SwiftUI
import UI

/// A row that opens a page (a meeting, a person, a tab).
struct DestinationLink: View {
    private let row: ItemRow<RowSymbol>
    private let destination: Destination
    @Environment(\.openDestination) private var openDestination

    init(
        _ title: String, context: String? = nil, systemImage: String, tint: Color = Palette.secondaryText,
        fact: RowFact? = nil, when: String? = nil, isLate: Bool = false, isNew: Bool = false,
        to destination: Destination
    ) {
        row = ItemRow(
            title, systemImage: systemImage, tint: tint, context: context, fact: fact, when: when, isLate: isLate,
            isNew: isNew)
        self.destination = destination
    }

    var body: some View {
        Button {
            openDestination(destination)
        } label: {
            row
        }
        .buttonStyle(.plain)
    }
}
