import AppKit
import Client
import QuickLook
import SwiftUI
import UI

/// An image on its own page (from the Gallery or a chat): the picture, its prompt, model and facts, fitted to the window.
struct ImagePage: View {
    let model: GalleryViewModel
    /// Its app path, its asset's key.
    let path: String
    @Environment(\.openDestination) private var openDestination
    @State private var widthClass = WidthClass.regular
    @State private var picture: NSImage?
    @State private var quickLook: URL?

    var body: some View {
        VStack(spacing: Spacing.large) {
            image
            if let item = model.item(path: path) { caption(item) }
        }
        .padding(widthClass.gutter)
        .frame(maxWidth: Layout.pageWideColumn, maxHeight: .infinity)
        .frame(maxWidth: .infinity)
        .measuresWidthClass($widthClass)
        .task(id: path) {
            await model.find(path: path)
            picture = await Thumbnails.shared.image(of: url, side: Layout.imagePageSide)
        }
        .quickLookPreview($quickLook)
        .focusable()
        .focusEffectDisabled()
        .onKeyPress(.leftArrow) { step(-1) }
        .onKeyPress(.rightArrow) { step(1) }
        .onKeyPress(.space) {
            quickLook = url
            return .handled
        }
        .toolbar {
            ToolbarItemGroup {
                if let chatId = model.item(path: path)?.chatId {
                    IconButton("bubble.left", help: GalleryCopy.openChat) { openDestination(.chat(id: chatId)) }
                }
                ShareLink(item: url) { Label(GalleryCopy.share, systemImage: "square.and.arrow.up") }
                    .help(GalleryCopy.share)
                Menu {
                    ImageActions(chatId: model.item(path: path)?.chatId, url: url, quickLook: $quickLook)
                } label: {
                    Label(GalleryCopy.more, systemImage: "ellipsis")
                }
                .help(GalleryCopy.more)
            }
        }
    }

    /// The picture, as large as the room the caption leaves, in its own shape.
    @ViewBuilder private var image: some View {
        if let picture {
            Image(nsImage: picture)
                .resizable()
                .scaledToFit()
                .clipShape(.rect(cornerRadius: Radius.medium))
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .accessibilityLabel(model.item(path: path).map(GalleryCopy.name) ?? GalleryCopy.title)
                .onTapGesture(count: 2) { quickLook = url }
        } else {
            Color.clear.frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    /// The file on disk.
    private var url: URL { model.fileURL(path: path) }

    /// The prompt (a few lines; all of it can be selected), then the model and when it was made.
    private func caption(_ item: GalleryItem) -> some View {
        ContentCard {
            VStack(alignment: .leading, spacing: Spacing.medium) {
                if let prompt = item.image?.prompt, !prompt.isEmpty {
                    Text(prompt)
                        .font(Typography.body)
                        .lineLimit(Layout.imageCaptionLines)
                        .textSelection(.enabled)
                        .help(prompt)
                }
                HStack(spacing: Spacing.medium) {
                    if let credit = item.model { ModelBadge(credit) }
                    Text(GalleryCopy.facts(item))
                        .font(Typography.caption)
                        .foregroundStyle(Palette.secondaryText)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .frame(maxWidth: Layout.pageColumn)
        .fixedSize(horizontal: false, vertical: true)
    }

    /// ←→: the next or previous loaded image, in place of this one.
    private func step(_ offset: Int) -> KeyPress.Result {
        guard let next = model.neighbor(of: path, step: offset) else { return .ignored }
        openDestination(.image(path: next.path))
        return .handled
    }
}
