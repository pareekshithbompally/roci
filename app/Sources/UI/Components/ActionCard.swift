import SwiftUI

/// How an `ActionCard`'s action went, said before its facts.
public enum ActionOutcome: Hashable, Sendable {
    case done(String)
    /// The person said no.
    case declined(String)
    /// `canRetry`: its choices stay, to try again.
    case failed(String, canRetry: Bool = true)

    /// Nothing is left to choose.
    fileprivate var isSettled: Bool {
        if case .failed(_, canRetry: true) = self { false } else { true }
    }
}

/// Where an `ActionCard` sits.
public enum ActionCardPlace: Hashable, Sendable {
    case reply
    /// Over the composer, asking; `waiting` more come after it.
    case composer(waiting: Int)
}

/// One thing the app did or asks to do, in the conversation: its app's glyph, what it is, one line of facts with how it
/// went, Undo and Open on that line, and under it any rows and its choices. Every such card is this one: in a reply, or
/// floating over the composer while it asks.
public struct ActionCard<Rows: View, Choices: View>: View {
    private let title: String
    private let glyph: Glyph
    private let outcome: ActionOutcome?
    private let facts: Text?
    private let isWorking: Bool
    private let place: ActionCardPlace
    private let onUndo: (() -> Void)?
    private let onOpen: (() -> Void)?
    private let rows: Rows
    private let choices: Choices

    public init(
        _ title: String, glyph: Glyph, outcome: ActionOutcome? = nil, facts: Text? = nil, isWorking: Bool = false,
        place: ActionCardPlace = .reply, onUndo: (() -> Void)? = nil, onOpen: (() -> Void)? = nil,
        @ViewBuilder rows: () -> Rows = { EmptyView() },
        @ViewBuilder choices: () -> Choices = { EmptyView() }
    ) {
        self.title = title
        self.glyph = glyph
        self.outcome = outcome
        self.facts = facts
        self.isWorking = isWorking
        self.place = place
        self.onUndo = onUndo
        self.onOpen = onOpen
        self.rows = rows()
        self.choices = choices()
    }

    public var body: some View {
        Group {
            switch place {
            case .reply: ContentCard { content }
            case .composer:
                VStack(alignment: .leading, spacing: Spacing.small) { content }
                    .padding(Spacing.medium)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .floatingSurface(cornerRadius: Radius.composer)
            }
        }
        .motion(Motion.standard, value: outcome)
        .motion(Motion.standard, value: isWorking)
    }

    @ViewBuilder private var content: some View {
        HStack(spacing: Spacing.medium) {
            glyph.view(style: .tile, tint: Palette.primaryText, size: IconSize.large)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: Spacing.hairline) {
                Text(title).font(Typography.heading)
                line.font(Typography.callout).foregroundStyle(Palette.secondaryText)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if case .composer(let waiting) = place, waiting > 0 {
                Text("\(waiting) more waiting").font(Typography.caption).foregroundStyle(Palette.secondaryText)
            }
            if isWorking { ProgressView().controlSize(.small) }
            if let onUndo { Button(String(localized: "Undo"), action: onUndo) }
            if let onOpen { Button(String(localized: "Open"), action: onOpen) }
        }
        rows
        if hasChoices {
            HStack(spacing: Spacing.small) { choices }
                .frame(maxWidth: .infinity, alignment: .trailing)
                .transition(.opacity)
        }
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
        case .failed(let words, _):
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
