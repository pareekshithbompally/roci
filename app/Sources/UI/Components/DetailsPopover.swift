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

    /// `title` heads it; `text` reads in full (a dictation); `content` is its own (a player); `actions`, the main one first.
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
            DetailsActions { actions }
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
    /// Shows `details` beside this view in the system's popover (its glass and its motion; a sheet on iPhone).
    public func detailsPopover<Details: View>(
        isPresented: Binding<Bool>, arrowEdge: Edge = .trailing, @ViewBuilder details: @escaping () -> Details
    ) -> some View {
        anchoredPopover(isPresented: isPresented, arrowEdge: arrowEdge, panel: details)
    }
}

/// A row's details for its ⓘ: whether they show, the ⓘ's toggle, and the popover's content, built only once it opens.
public struct RowDetails {
    let isPresented: Binding<Bool>
    let toggle: () -> Void
    let content: () -> AnyView

    public init<Content: View>(
        isPresented: Binding<Bool>, toggle: @escaping () -> Void, @ViewBuilder content: @escaping () -> Content
    ) {
        self.isPresented = isPresented
        self.toggle = toggle
        self.content = { AnyView(content()) }
    }

    /// Closed details with nothing in them, for previews.
    static var preview: RowDetails { RowDetails(isPresented: .constant(false), toggle: {}) { EmptyView() } }
}

/// A row's ⓘ, as Reminders shows it: its details pop out from it; it fades in while its row is hovered or selected.
public struct InfoButton: View {
    private let isVisible: Bool
    private let details: RowDetails

    public init(isVisible: Bool, details: RowDetails) {
        self.isVisible = isVisible
        self.details = details
    }

    public var body: some View {
        IconButton("info.circle", help: String(localized: "Show Details"), tone: .accent, action: details.toggle)
            .shownOnHover(isVisible)
            .motion(Motion.quick, value: isVisible)
            .detailsPopover(isPresented: details.isPresented) { details.content() }
    }
}

#Preview("Details popover", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewTall)) {
    VStack(alignment: .leading, spacing: Spacing.large) {
        DetailsPopover(
            title: "Send the revised call script to the vendor",
            facts: [
                Fact("Due", "Yesterday"), Fact("Owner", "Me"),
                Fact("Meeting", "Launch Readiness and Career Planning with the Platform Team"),
            ]
        ) {
            ItemAction("Mark as Done", systemImage: "checkmark.circle") {}
            ItemAction("Edit…", systemImage: "pencil") {}
            Menu {
                Button("In 1 Hour") {}
            } label: {
                Label("Remind Me", systemImage: "bell")
            }
            .fixedSize()
            ItemAction("Open Meeting", systemImage: "arrow.up.forward") {}
            ItemAction("Delete…", systemImage: "trash", role: .destructive) {}
        }
        DetailsPopover(
            text: "Draft the Crestline update email with the new meter numbers and the shipment date.",
            facts: [Fact("Length", "0:42"), Fact("Model", "Parakeet")]
        ) {
            CopyButton("Draft", title: "Copy")
            ItemAction("Delete…", systemImage: "trash", role: .destructive) {}
        }
        InfoButton(isVisible: true, details: .preview)
    }
    .padding(Spacing.large)
    .background(Palette.raised)
}
