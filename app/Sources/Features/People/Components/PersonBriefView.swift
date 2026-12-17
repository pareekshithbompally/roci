import Client
import SwiftUI
import UI

/// Someone a coming meeting is with: their name (opens their page), when you last met, what is open and what is remembered.
struct PersonBriefView: View {
    let brief: PersonBrief
    let onOpen: (String) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: .zero) {
            Button {
                onOpen(brief.person.id)
            } label: {
                Row(brief.person.name, systemImage: SessionSymbol.of(brief.person)) {
                    if let last = brief.lastMeeting { quiet(PeopleCopy.lastMet(last.createdAt)) }
                }
            }
            .buttonStyle(.plain)
            VStack(alignment: .leading, spacing: Spacing.xSmall) {
                ForEach(brief.theirTodos) { line($0.text, "circle", TodosCopy.due($0)) }
                ForEach(brief.yourTodos) { line($0.text, "circle", PeopleCopy.yours(TodosCopy.due($0))) }
                ForEach(brief.facts, id: \.self) { line($0, SessionSymbol.memory) }
            }
            .padding(.horizontal, Spacing.snug)
        }
    }

    /// One thing open or remembered, wrapping, its fact on a quieter line.
    private func line(_ text: String, _ systemImage: String, _ fact: String = "") -> some View {
        HStack(alignment: .firstTextBaseline, spacing: Spacing.small) {
            Image(systemName: systemImage).foregroundStyle(Palette.secondaryText)
            VStack(alignment: .leading, spacing: .zero) {
                Text(text).fixedSize(horizontal: false, vertical: true)
                if !fact.isEmpty { quiet(fact) }
            }
        }
        .font(Typography.callout)
        .accessibilityElement(children: .combine)
    }

    private func quiet(_ text: String) -> some View {
        Text(text).font(Typography.figure).foregroundStyle(Palette.secondaryText)
    }
}
