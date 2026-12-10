import SwiftUI

/// An item's details beside it, as Calendar and Reminders show them: its title or words, content, facts and actions.
public struct DetailsPopover<Content: View, Actions: View>: View {
    private let title: String?
    private let text: String?
    /// What Read Aloud is saying now in `text` (a saved reply playing).
    private let highlight: SpokenHighlight?
    private let facts: [Fact]
    private let content: Content
    private let actions: Actions

    /// `title` heads it; `text` reads in full (a dictation); `content` is its own (a player); `actions`, its buttons.
    public init(
        title: String? = nil, text: String? = nil, highlight: SpokenHighlight? = nil, facts: [Fact] = [],
        @ViewBuilder content: () -> Content,
        @ViewBuilder actions: () -> Actions
    ) {
        self.title = title
        self.text = text
        self.highlight = highlight
        self.facts = facts
        self.content = content()
        self.actions = actions()
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.medium) {
            if let title {
                Text(title)
                    .font(Typography.heading)
                    .foregroundStyle(Palette.primaryText)
                    .textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if let text {
                ScrollView {
                    SpokenText(text, highlight: highlight).textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .scrollBounceBehavior(.basedOnSize)
                .frame(maxHeight: Layout.detailsTextMaxHeight)
                .fixedSize(horizontal: false, vertical: true)
            }
            content
            if !facts.isEmpty {
                Divider()
                FactRows(facts: facts)
            }
            Group(subviews: actions) { buttons in
                if !buttons.isEmpty {
                    HStack(spacing: Spacing.small) {
                        Spacer(minLength: .zero)
                        buttons
                    }
                }
            }
        }
        .font(Typography.body)
        .foregroundStyle(Palette.primaryText)
        .padding(Spacing.large)
        .frame(width: Layout.detailsPopoverWidth, alignment: .leading)
    }
}

extension DetailsPopover where Content == EmptyView {
    public init(title: String? = nil, text: String? = nil, facts: [Fact] = [], @ViewBuilder actions: () -> Actions) {
        self.init(title: title, text: text, facts: facts, content: { EmptyView() }, actions: actions)
    }
}

extension View {
    /// Shows `details` from this view's trailing end, where a row's ⓘ sits, in the system's popover (a sheet on iPhone).
    public func detailsPopover<Details: View>(
        isPresented: Binding<Bool>, arrowEdge: Edge = .trailing, @ViewBuilder details: @escaping () -> Details
    ) -> some View {
        anchoredPopover(isPresented: isPresented, anchor: .point(.trailing), arrowEdge: arrowEdge, panel: details)
    }
}

/// A row's ⓘ, as Reminders shows it: opens the row's details; it fades in while its row is hovered or selected.
public struct InfoButton: View {
    private let isVisible: Bool
    private let action: () -> Void

    public init(isVisible: Bool, action: @escaping () -> Void) {
        self.isVisible = isVisible
        self.action = action
    }

    public var body: some View {
        IconButton("info.circle", help: String(localized: "Show Details"), tone: .accent, action: action)
            .opacity(isVisible ? 1 : 0)
            .allowsHitTesting(isVisible)
            .motion(Motion.quick, value: isVisible)
    }
}

#Preview("Details popover", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewTall)) {
    VStack(alignment: .leading, spacing: Spacing.large) {
        DetailsPopover(
            title: "Send the revised call script to the vendor",
            facts: [Fact("Due", "Yesterday"), Fact("Owner", "Me"), Fact("Meeting", "WLP weekly")]
        ) {
            Button("Edit…") {}
        }
        DetailsPopover(
            text: "Draft the Crestline update email with the new meter numbers and the shipment date.",
            facts: [Fact("Length", "0:42"), Fact("Model", "Parakeet")]
        ) {
            Button("Copy") {}
        }
        InfoButton(isVisible: true) {}
    }
    .padding(Spacing.large)
    .background(Palette.raised)
}
