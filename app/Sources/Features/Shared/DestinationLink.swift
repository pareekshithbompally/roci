import SwiftUI
import UI

/// A row that opens a page (a meeting, a person, a tab).
struct DestinationLink<Leading: View>: View {
    private let row: ItemRow<Leading>
    private let destination: Destination
    @Environment(\.openDestination) private var openDestination

    init(
        _ title: String, context: String? = nil, fact: RowFact? = nil, when: String? = nil, isLate: Bool = false,
        isNew: Bool = false, to destination: Destination, @ViewBuilder leading: () -> Leading
    ) {
        row = ItemRow(
            title, context: context, fact: fact, when: when, isLate: isLate, isNew: isNew, leading: leading)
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

extension DestinationLink where Leading == RowSymbol {
    init(
        _ title: String, context: String? = nil, systemImage: String, tint: Color = Palette.secondaryText,
        fact: RowFact? = nil, when: String? = nil, isLate: Bool = false, isNew: Bool = false,
        to destination: Destination
    ) {
        self.init(
            title, context: context, fact: fact, when: when, isLate: isLate, isNew: isNew, to: destination
        ) { RowSymbol(systemImage, tint: tint) }
    }
}
