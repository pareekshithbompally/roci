import SwiftUI

/// A model's card, shown from its info button: its logo, name and repository, its facts as label–value rows, a link to
/// its page, and its actions (docs/design-system.md §5).
public struct ModelCard<Actions: View>: View {
    private let glyph: Glyph
    private let name: String
    private let repository: String
    private let facts: [(label: String, value: String)]
    private let link: (title: String, url: URL)?
    private let actions: Actions

    public init(
        glyph: Glyph, name: String, repository: String, facts: [(label: String, value: String)],
        link: (title: String, url: URL)? = nil, @ViewBuilder actions: () -> Actions
    ) {
        self.glyph = glyph
        self.name = name
        self.repository = repository
        self.facts = facts
        self.link = link
        self.actions = actions()
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.medium) {
            HStack(spacing: Spacing.snug) {
                glyph.view(size: IconSize.xLarge, tint: Palette.secondaryText)
                VStack(alignment: .leading, spacing: Spacing.hairline) {
                    Text(name).font(Typography.title3).foregroundStyle(Palette.primaryText)
                    Text(repository).font(Typography.monospaced).foregroundStyle(Palette.secondaryText)
                        .textSelection(.enabled)
                }
            }
            Grid(alignment: .leading, horizontalSpacing: Spacing.large, verticalSpacing: Spacing.small) {
                ForEach(facts, id: \.label) { fact in
                    GridRow {
                        Text(fact.label).foregroundStyle(Palette.secondaryText)
                        Text(fact.value).foregroundStyle(Palette.primaryText)
                    }
                    .font(Typography.body)
                }
            }
            HStack {
                if let link {
                    Link(destination: link.url) {
                        Label(link.title, systemImage: "arrow.up.right.square")
                            .foregroundStyle(Palette.copper)
                    }
                    .font(Typography.body)
                }
                Spacer(minLength: Spacing.large)
                actions
            }
        }
        .padding(Spacing.large)
        .frame(width: Layout.sheetWidth, alignment: .leading)
    }
}

extension View {
    /// Shows a model's card beside this view (its info button): the one popover the design system approves
    /// (docs/design-system.md §5).
    public func modelCard<Card: View>(isPresented: Binding<Bool>, @ViewBuilder card: @escaping () -> Card) -> some View
    {
        popover(isPresented: isPresented, arrowEdge: .trailing, content: card)
    }
}

#Preview("Model card", traits: .fixedLayout(width: Layout.sheetWidth, height: Layout.previewShort + 60)) {
    ModelCard(
        glyph: .symbol("cpu"), name: "Gemma 4 E2B", repository: "ggml-org/gemma-4-E2B-it-GGUF",
        facts: [("Job", "Chat"), ("Size", "3.1 GB"), ("Context", "128K tokens")],
        link: URL(string: "https://huggingface.co/ggml-org/gemma-4-E2B-it-GGUF").map { ("View on Hugging Face", $0) }
    ) {
        IconButton("trash", help: "Delete", tone: .destructive) {}
    }
    .background(Palette.page)
}
