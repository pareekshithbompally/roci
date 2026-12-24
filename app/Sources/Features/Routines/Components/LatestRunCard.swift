import Client
import SwiftUI
import UI

/// A routine's newest run: what it found, when, and what waits in it; it opens its result.
struct LatestRunCard: View {
    let run: RoutineRun
    @Environment(\.openDestination) private var openDestination

    var body: some View {
        if let chat = run.chatId {
            Button {
                openDestination(.result(chatId: chat))
            } label: {
                card.contentShape(.rect)
            }
            .buttonStyle(.plain)
        } else {
            card
        }
    }

    private var card: some View {
        ContentCard {
            Text(RoutinesCopy.headline(run))
                .font(Typography.title3)
                .foregroundStyle(Palette.primaryText)
                .fixedSize(horizontal: false, vertical: true)
            HStack(spacing: Spacing.small) {
                Text(RoutinesCopy.ran(run)).font(Typography.figure).foregroundStyle(Palette.secondaryText)
                if run.waiting > 0 {
                    StatusBadge(RoutinesCopy.toApprove(run.waiting), tone: .active, systemImage: "hand.raised")
                }
            }
        }
    }
}

#Preview("Latest run", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    LatestRunCard(
        run: RoutineRun(
            id: "run", routineId: "brief", routineName: "Meeting Brief",
            headline: "Priya wants the pricing answer first", createdAt: .now, waiting: 2)
    )
    .padding(Layout.sectionGap)
    .background(Palette.page)
}
