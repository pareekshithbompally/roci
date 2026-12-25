import Client
import SwiftUI
import UI

/// What a reply drew on, as one control ("7 sources"): its popover lists them grouped by kind; choosing one opens it.
struct SourcesButton: View {
    let sources: [ReplySource]
    @Environment(\.openURL) private var openURL
    @Environment(\.openDestination) private var openDestination
    @Environment(\.appleApps) private var apps
    @State private var isOpen = false

    /// The kinds it has, in the list's order.
    private var kinds: [ReplySource.Kind] {
        ReplySource.Kind.allCases.filter { kind in sources.contains { $0.kind == kind } }
    }

    var body: some View {
        let title = ReplyWords.sources(sources.count)
        Button {
            isOpen.toggle()
        } label: {
            Label(title, systemImage: ReplySource.Kind.symbol(of: kinds))
        }
        .buttonStyle(.chip)
        .fixedSize()
        .listPopover(isPresented: $isOpen) {
            ListPopover(title) {
                ForEach(kinds, id: \.self) { kind in
                    SidebarSectionLabel(kind.heading).frame(maxWidth: .infinity, alignment: .leading)
                    ForEach(rows(of: kind)) { row in
                        ListPopoverRow(
                            row.source.title, detail: row.opening.detail, excerpt: row.opening.excerpt,
                            systemImage: kind.symbol
                        ) {
                            isOpen = false
                            open(row.source, at: row.opening)
                        }
                        .disabled(kind == .web && row.source.webURL == nil)
                    }
                }
            }
        }
    }

    /// A source at one of its places. Its id is the list's own: a lazy list leaves out rows whose ids repeat.
    private struct SourceRow: Identifiable {
        let id: String
        let source: ReplySource
        let opening: ReplySource.Opening
    }

    private func rows(of kind: ReplySource.Kind) -> [SourceRow] {
        sources.filter { $0.kind == kind }.flatMap { source in
            source.openings.enumerated().map { place, opening in
                SourceRow(id: "\(source.key)#\(place)", source: source, opening: opening)
            }
        }
    }

    private func open(_ source: ReplySource, at opening: ReplySource.Opening) {
        if let destination = opening.destination {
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
    SourcesButton(sources: [
        .meeting(
            id: "m1", title: "Atlas Pricing Review", at: at,
            excerpt: "Atlas Pro is set at 1,499 dollars, with no launch discount."),
        .meeting(id: "m2", title: "Atlas Weekly Sync", at: at, excerpt: "The launch moves to February 10."),
        .entity(Entity(id: "e1", name: "Priya Raman", entityType: "person", meetings: 6)),
        .document(
            path: "assets/h.pdf", name: "Atlas field service handbook",
            passages: [
                .init(page: 12, quote: nil, excerpt: "A battery swap takes 12 minutes."),
                .init(page: 40, quote: nil, excerpt: "A swap needs two people."),
            ]),
        .chat(id: "c1", title: "Team offsite", excerpt: "The offsite is in Goa on 12 March."),
        .web(url: "https://www.rust-lang.org/", title: "Rust"),
    ])
    .padding(Spacing.large)
    .background(Palette.page)
}
