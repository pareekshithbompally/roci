import SwiftUI

/// A labelled value in a card: its label in a column of its own, the value beside it, whole.
public struct CardFact: View {
    private let label: String
    private let value: String

    public init(_ label: String, _ value: String) {
        self.label = label
        self.value = value
    }

    public var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: Spacing.medium) {
            Text(label)
                .foregroundStyle(Palette.secondaryText)
                .frame(width: Layout.cardLabel, alignment: .leading)
            Text(value)
                .foregroundStyle(Palette.primaryText)
                .textSelection(.enabled)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .font(Typography.body)
        .accessibilityElement(children: .combine)
    }
}

#Preview("Card facts") {
    ContentCard {
        CardFact("When", "Fridays at 4:00 PM")
        CardFact("Uses", "Meetings & Chats, To-dos and a value long enough to take a second line of its own")
    }
    .frame(width: Layout.chatColumn)
    .padding()
}
