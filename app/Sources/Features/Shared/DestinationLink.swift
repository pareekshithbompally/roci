import SwiftUI
import UI

/// A row that opens a page (a meeting, a person, a tab): its title, a line under it, its fact at the end.
struct DestinationLink<Fact: View>: View {
    private let title: String
    private let detail: String?
    private let systemImage: String?
    private let tint: Color
    private let destination: Destination
    private let fact: Fact
    @Environment(\.openDestination) private var openDestination

    init(
        _ title: String, detail: String? = nil, systemImage: String? = nil, tint: Color = Palette.secondaryText,
        to destination: Destination, @ViewBuilder fact: () -> Fact
    ) {
        self.title = title
        self.detail = detail
        self.systemImage = systemImage
        self.tint = tint
        self.destination = destination
        self.fact = fact()
    }

    var body: some View {
        Button {
            openDestination(destination)
        } label: {
            Row(title, detail: detail.map { HighlightedText(text: $0) }, systemImage: systemImage, tint: tint) {
                fact.font(Typography.figure).fontWeight(Typography.regularWeight).foregroundStyle(Palette.secondaryText)
            }
        }
        .buttonStyle(.plain)
    }
}
