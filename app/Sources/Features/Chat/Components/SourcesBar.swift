import Client
import SwiftUI
import UI

/// What a reply drew on: one chip per kind it has (meetings, documents, chats, web), each a native menu of its sources.
struct SourcesBar: View {
    let sources: [ReplySource]

    var body: some View {
        HStack(spacing: Spacing.xSmall) {
            ForEach(ReplySource.Kind.allCases, id: \.self) { kind in
                let ofKind = sources.filter { $0.kind == kind }
                if !ofKind.isEmpty { SourceChip(kind: kind, sources: ofKind) }
            }
        }
    }
}

/// One kind's sources: each item names a source and when or where, with the words it was drawn on; choosing it opens it.
private struct SourceChip: View {
    let kind: ReplySource.Kind
    let sources: [ReplySource]
    @Environment(\.openURL) private var openURL
    @Environment(\.openDestination) private var openDestination

    var body: some View {
        Menu {
            ForEach(sources, id: \.key) { source in
                Button {
                    open(source)
                } label: {
                    MenuOption(
                        source.title,
                        detail: [source.detail, source.excerpt].compactMap { $0 }.joined(
                            separator: MenuOption.factSeparator))
                }
                .disabled(source.destination == nil && source.webURL == nil)
            }
        } label: {
            Label(kind.count(sources.count), systemImage: kind.symbol)
        }
        .buttonStyle(.chip)
        .menuIndicator(.hidden)
        .fixedSize()
    }

    private func open(_ source: ReplySource) {
        if let destination = source.destination {
            openDestination(destination)
        } else if let url = source.webURL {
            openURL(url)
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
        .document(
            path: "assets/h.md", name: "Atlas field service handbook", page: 2,
            excerpt: "A battery swap takes 12 minutes."),
        .chat(id: "c1", title: "Team offsite", excerpt: "The offsite is in Goa on 12 March."),
        .web(url: "https://www.rust-lang.org/", title: "Rust"),
    ])
    .padding(Spacing.large)
    .background(Palette.page)
}
