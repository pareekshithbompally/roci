import Client
import SwiftUI
import UI

/// The new chat page's suggestions, in the room they are given; none show where they don't fit.
struct StartCards: View {
    let model: StartCardsModel

    var body: some View {
        ViewThatFits(in: .vertical) {
            cards
            Color.clear
        }
        .motion(Motion.standard, value: model.cards)
        .task { await model.follow() }
    }

    /// The minutes to a meeting count down while they are on screen.
    private var cards: some View {
        TimelineView(.everyMinute) { clock in
            OfferGroup {
                ForEach(model.cards) { card in
                    OfferCard(StartCopy.offer(card, now: clock.date)) { Task { await model.take(card) } }
                }
            }
        }
    }
}

#Preview("Start cards", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
    StartCards(model: StartCardsModel(client: MockClient.demo()))
        .padding(Layout.sectionGap)
        .background(Palette.page)
}
