import SwiftUI

/// A model's card, shown from its info button: a strip in its logo's tint (the copper AI gradient for a mono logo) with
/// the logo hanging over its edge, then its name and repository, its facts, a link to its page, and its actions. As wide
/// as its content, between `Layout.modelCardMinWidth` and `modelCardMaxWidth` (docs/design-system.md §5).
public struct ModelCard<Actions: View>: View {
    private let logo: String
    private let name: String
    private let repository: String
    private let facts: [(label: String, value: String)]
    private let link: (title: String, url: URL)?
    private let actions: Actions

    /// `logo`: its logo tile (`Art.logo`).
    public init(
        logo: String, name: String, repository: String, facts: [(label: String, value: String)],
        link: (title: String, url: URL)? = nil, @ViewBuilder actions: () -> Actions
    ) {
        self.logo = logo
        self.name = name
        self.repository = repository
        self.facts = facts
        self.link = link
        self.actions = actions()
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.medium) {
            VStack(alignment: .leading, spacing: Spacing.hairline) {
                Text(name).font(Typography.title3).foregroundStyle(Palette.primaryText)
                // One line, cut in the middle where it is long (as Finder shows paths); the whole on hover.
                Text(repository).font(Typography.code).foregroundStyle(Palette.secondaryText)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .help(repository)
                    .textSelection(.enabled)
            }
            Grid(alignment: .leading, horizontalSpacing: Spacing.large, verticalSpacing: Spacing.xSmall) {
                ForEach(facts, id: \.label) { fact in
                    GridRow {
                        Text(fact.label).foregroundStyle(Palette.secondaryText)
                        Text(fact.value).foregroundStyle(Palette.primaryText).lineLimit(1)
                    }
                    .font(Typography.callout)
                }
            }
            HStack(spacing: Spacing.small) {
                if let link {
                    Link(destination: link.url) {
                        Label(link.title, systemImage: "arrow.up.right.square")
                            .foregroundStyle(Palette.copper)
                    }
                    .font(Typography.callout)
                }
                Spacer(minLength: Spacing.medium)
                actions
            }
        }
        .padding(.horizontal, Spacing.large)
        .padding(.top, Layout.modelCardStrip + Layout.modelCardLogoOverlap + Spacing.small)
        .padding(.bottom, Spacing.large)
        // As wide as its content within the bounds; as tall as that width makes it.
        .frame(minWidth: Layout.modelCardMinWidth, maxWidth: Layout.modelCardMaxWidth, alignment: .leading)
        .fixedSize(horizontal: true, vertical: false)
        // The strip is a layer behind the content at a fixed height, so wrapping text never squeezes it.
        .background(alignment: .top) {
            Color.clear
                .frame(height: Layout.modelCardStrip)
                .frame(maxWidth: .infinity)
                .tintWash(LogoTint.of(logo: logo))
        }
        .overlay(alignment: .topLeading) {
            LogoTile(logo, size: IconSize.xLarge)
                .padding(Spacing.hairline)
                .background(Palette.raised, in: .rect(cornerRadius: Radius.card))
                .offset(
                    x: Spacing.large - Spacing.hairline,
                    y: Layout.modelCardStrip + Layout.modelCardLogoOverlap - IconSize.xLarge - Spacing.hairline)
        }
        .background(Palette.raised)
        .clipShape(.rect(cornerRadius: Radius.card))
    }
}

extension View {
    /// Shows a model's card beside this view (its info button): the one popover the design system approves
    /// (docs/design-system.md §5).
    public func modelCard<Card: View>(isPresented: Binding<Bool>, @ViewBuilder card: @escaping () -> Card) -> some View
    {
        anchoredPopover(isPresented: isPresented, arrowEdge: .trailing, panel: card)
    }
}

#Preview("Model card", traits: .sizeThatFitsLayout) {
    HStack(alignment: .top, spacing: Spacing.large) {
        ModelCard(
            logo: "gemma", name: "Gemma 4 E2B", repository: "ggml-org/gemma-4-E2B-it-GGUF",
            facts: [("Job", "Chat"), ("Size", "3.1 GB"), ("Context", "131,072 tokens")],
            link: URL(string: "https://huggingface.co/ggml-org/gemma-4-E2B-it-GGUF").map { ("Hugging Face", $0) }
        ) {
            IconButton("trash", help: "Delete", tone: .destructive) {}
        }
        ModelCard(logo: "ai", name: "Search", repository: "ggml-org/embeddinggemma-2-GGUF", facts: [("Size", "865 MB")])
        {
            EmptyView()
        }
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
