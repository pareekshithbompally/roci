import Client
import SwiftUI
import UI

/// What a reply drew on from your own things: one chip per kind it has, each opening its sources in a popover. Web is
/// the action bar's globe (`SourceButton(.web, …, asIcon: true)`).
struct SourcesBar: View {
    let sources: [ReplySource]

    var body: some View {
        // Chips wrap to a new line rather than run past a narrow column.
        FlowLayout(spacing: Spacing.xSmall) {
            ForEach(ReplySource.Kind.allCases.filter { $0 != .web }, id: \.self) { kind in
                let ofKind = sources.filter { $0.kind == kind }
                if !ofKind.isEmpty { SourceButton(kind, sources: ofKind) }
            }
        }
    }
}

/// One kind's sources, as a chip with their count or a bare icon: each row names a source and when or where, with the
/// words it was drawn on; choosing it opens it.
struct SourceButton: View {
    let kind: ReplySource.Kind
    let sources: [ReplySource]
    let asIcon: Bool
    @Environment(\.openURL) private var openURL
    @Environment(\.openDestination) private var openDestination
    @Environment(\.appleApps) private var apps
    @State private var isOpen = false

    init(_ kind: ReplySource.Kind, sources: [ReplySource], asIcon: Bool = false) {
        self.kind = kind
        self.sources = sources
        self.asIcon = asIcon
    }

    var body: some View {
        trigger.listPopover(isPresented: $isOpen) {
            ListPopover(kind.count(sources.count)) {
                ForEach(sources, id: \.key) { source in
                    ListPopoverRow(
                        source.title, detail: source.detail, excerpt: source.excerpt, systemImage: kind.symbol
                    ) {
                        isOpen = false
                        open(source)
                    }
                    .disabled(source.kind == .web && source.webURL == nil)
                }
            }
        }
    }

    @ViewBuilder private var trigger: some View {
        if asIcon {
            IconButton(kind.symbol, help: kind.count(sources.count)) { isOpen.toggle() }
        } else {
            Button {
                isOpen.toggle()
            } label: {
                Label(kind.count(sources.count), systemImage: kind.symbol)
            }
            .buttonStyle(.chip)
            .fixedSize()
        }
    }

    private func open(_ source: ReplySource) {
        if let destination = source.destination {
            openDestination(destination)
        } else if let url = source.webURL {
            openURL(url)
        } else if case .note(let id, _, _) = source {
            apps.openNote(id)
        }
    }
}

#Preview("Sources") {
    let at = Date(timeIntervalSince1970: 1_795_000_000)
    SourcesBar(sources: [
        .meeting(
            id: "m1", title: "Atlas Pricing Review", at: at,
            excerpt: "Atlas Pro is set at 1,499 dollars, with no launch discount."),
        .meeting(id: "m2", title: "Atlas Weekly Sync", at: at, excerpt: "The launch moves to February 10."),
        .entity(Entity(id: "e1", name: "Priya Raman", entityType: "person", meetings: 6)),
        .document(
            path: "assets/h.md", name: "Atlas field service handbook", page: 2,
            excerpt: "A battery swap takes 12 minutes."),
        .chat(id: "c1", title: "Team offsite", excerpt: "The offsite is in Goa on 12 March."),
        .web(url: "https://www.rust-lang.org/", title: "Rust"),
    ])
    .padding(Spacing.large)
    .background(Palette.page)
}
