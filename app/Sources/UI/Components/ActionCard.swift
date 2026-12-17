import SwiftUI

/// How an `ActionCard`'s action went, said before its facts.
public enum ActionOutcome: Hashable, Sendable {
    case done(String)
    /// The person said no.
    case declined(String)
    case failed(String)

    /// Nothing is left to choose.
    fileprivate var isSettled: Bool {
        if case .failed = self { false } else { true }
    }
}

/// One thing the app did or asks to do, in the conversation: its app's glyph, what it is, one line of facts with how it
/// went, an Open button on that line, and under it any rows and at most two main choices. Every such card is this one.
public struct ActionCard<Rows: View, Choices: View>: View {
    private let title: String
    private let glyph: Glyph
    private let outcome: ActionOutcome?
    private let facts: Text?
    private let isWorking: Bool
    private let onOpen: (() -> Void)?
    private let rows: Rows
    private let choices: Choices

    public init(
        _ title: String, glyph: Glyph, outcome: ActionOutcome? = nil, facts: Text? = nil, isWorking: Bool = false,
        onOpen: (() -> Void)? = nil, @ViewBuilder rows: () -> Rows = { EmptyView() },
        @ViewBuilder choices: () -> Choices = { EmptyView() }
    ) {
        self.title = title
        self.glyph = glyph
        self.outcome = outcome
        self.facts = facts
        self.isWorking = isWorking
        self.onOpen = onOpen
        self.rows = rows()
        self.choices = choices()
    }

    public var body: some View {
        ContentCard {
            HStack(spacing: Spacing.medium) {
                glyph.view(style: .tile, tint: Palette.primaryText, size: IconSize.large)
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: Spacing.hairline) {
                    Text(title).font(Typography.heading)
                    line.font(Typography.callout).foregroundStyle(Palette.secondaryText)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if isWorking { ProgressView().controlSize(.small) }
                if let onOpen { Button(String(localized: "Open"), action: onOpen) }
            }
            rows
            if hasChoices {
                HStack(spacing: Spacing.small) { choices }
                    .frame(maxWidth: .infinity, alignment: .trailing)
                    .transition(.opacity)
            }
        }
        .motion(Motion.standard, value: outcome)
        .motion(Motion.standard, value: isWorking)
    }

    /// Its choices go once one is made; after a failure they stay, to try again.
    private var hasChoices: Bool {
        Choices.self != EmptyView.self && !isWorking && outcome?.isSettled != true
    }

    @ViewBuilder private var line: some View {
        let words = outcome.map(Self.words)
        if let words, let facts {
            Text("\(words) · \(facts)")
        } else if let only = words ?? facts {
            only
        }
    }

    private static func words(_ outcome: ActionOutcome) -> Text {
        switch outcome {
        case .done(let words):
            Text("\(Image(systemName: "checkmark.circle.fill")) \(words)").foregroundStyle(Palette.success)
        case .declined(let words):
            Text("\(Image(systemName: "minus.circle")) \(words)")
        case .failed(let words):
            Text("\(Image(systemName: "exclamationmark.triangle")) \(words)").foregroundStyle(Palette.failure)
        }
    }
}

#Preview("Action cards", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneWidth)) {
    VStack(spacing: Spacing.medium) {
        ActionCard(
            "Pricing options for Q1", glyph: .symbol("note.text"), outcome: .done("Saved to Notes"),
            facts: Text("Roci folder"), onOpen: {})
        ActionCard(
            "Pricing review", glyph: .symbol("calendar"), facts: Text("Fri 18 Dec · 15:00 – 16:00 · Work"),
            choices: {
                Button("Not Now") {}
                Button("Add Event") {}.buttonStyle(.borderedProminent)
            })
        ActionCard("Email Ana", glyph: .symbol("checklist"), facts: Text("Due 18 December"), isWorking: true)
        ActionCard("Buy a boat", glyph: .symbol("checklist"), outcome: .declined("Not added"))
        ActionCard("Pricing review", glyph: .symbol("calendar"), outcome: .failed("Couldn’t save it"))
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
