import SwiftUI

/// A labelled value in a card: its label in a column of its own, the value beside it, whole.
public struct CardFact<Value: View>: View {
    private let label: String
    private let isText: Bool
    private let value: Value

    /// A value of its own drawing: a field, or tokens.
    public init(_ label: String, @ViewBuilder value: () -> Value) {
        self.label = label
        isText = false
        self.value = value()
    }

    public var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: Spacing.medium) {
            Text(label)
                .foregroundStyle(Palette.secondaryText)
                .frame(width: Layout.cardLabel, alignment: .leading)
            value
                .textFieldStyle(.roundedBorder)
                .textSelection(.enabled)
                .foregroundStyle(Palette.primaryText)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .font(Typography.body)
        .accessibilityElement(children: isText ? .combine : .contain)
    }
}

extension CardFact where Value == Text {
    public init(_ label: String, _ value: String) {
        self.label = label
        isText = true
        self.value = Text(value)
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
