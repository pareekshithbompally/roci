import AppKit
import Client
import QuickLook
import SwiftUI
import UI

/// One Gallery image on its own page: the picture fitted to the wide column, then its prompt, model and facts.
struct ImagePage: View {
    let model: GalleryViewModel
    let item: GalleryItem
    @Environment(\.openDestination) private var openDestination
    @State private var picture: NSImage?
    @State private var quickLook: URL?

    var body: some View {
        DestinationPage(width: .wide) {
            VStack(alignment: .leading, spacing: Spacing.large) {
                if let picture {
                    Image(nsImage: picture)
                        .resizable()
                        .scaledToFit()
                        .clipShape(.rect(cornerRadius: Radius.medium))
                        .frame(maxWidth: .infinity)
                        .accessibilityLabel(GalleryCopy.name(item))
                }
                ContentCard {
                    VStack(alignment: .leading, spacing: Spacing.medium) {
                        if let prompt = item.image?.prompt, !prompt.isEmpty {
                            Text(prompt).font(Typography.body).textSelection(.enabled)
                        }
                        HStack(spacing: Spacing.medium) {
                            if let credit = item.model { ModelBadge(credit) }
                            Text(GalleryCopy.facts(item)).font(Typography.caption)
                                .foregroundStyle(Palette.secondaryText)
                        }
                    }
                }
                .frame(maxWidth: Layout.pageColumn)
                .frame(maxWidth: .infinity)
            }
        }
        .task(id: item.id) { picture = await Self.read(model.fileURL(item)).flatMap(NSImage.init(data:)) }
        .quickLookPreview($quickLook)
        .focusable()
        .focusEffectDisabled()
        .onKeyPress(.leftArrow) { step(-1) }
        .onKeyPress(.rightArrow) { step(1) }
        .onKeyPress(.space) {
            quickLook = model.fileURL(item)
            return .handled
        }
        .toolbar {
            ToolbarItemGroup {
                if let chatId = item.chatId {
                    IconButton("bubble.left", help: GalleryCopy.openChat) { openDestination(.chat(id: chatId)) }
                }
                ShareLink(item: model.fileURL(item)) { Label(GalleryCopy.share, systemImage: "square.and.arrow.up") }
                    .help(GalleryCopy.share)
                Menu {
                    ImageActions(item: item, url: model.fileURL(item), quickLook: $quickLook)
                } label: {
                    Label(GalleryCopy.more, systemImage: "ellipsis")
                }
                .help(GalleryCopy.more)
            }
        }
    }

    /// The file's bytes, read off the main thread.
    @concurrent private static func read(_ url: URL) async -> Data? {
        try? Data(contentsOf: url)
    }

    /// ←→: the next or previous loaded image, in place of this one.
    private func step(_ offset: Int) -> KeyPress.Result {
        guard let next = model.neighbor(of: item.id, step: offset) else { return .ignored }
        openDestination(.image(id: next.id))
        return .handled
    }
}
