import Client
import QuickLook
import SwiftUI
import UI

/// One Gallery image on its own page: the picture and its prompt, model and facts, fitted to the window together.
struct ImagePage: View {
    let model: GalleryViewModel
    let item: GalleryItem
    @Environment(\.openDestination) private var openDestination
    @State private var widthClass = WidthClass.regular
    @State private var picture: NSImage?
    @State private var quickLook: URL?

    var body: some View {
        VStack(spacing: Spacing.large) {
            image
            caption
        }
        .padding(widthClass.gutter)
        .frame(maxWidth: Layout.pageWideColumn, maxHeight: .infinity)
        .frame(maxWidth: .infinity)
        .measuresWidthClass($widthClass)
        .task(id: item.id) {
            picture = await Thumbnails.shared.image(of: model.fileURL(item), side: Layout.imagePageSide)
        }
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

    /// The picture, as large as the room the caption leaves, in its own shape.
    @ViewBuilder private var image: some View {
        if let picture {
            Image(nsImage: picture)
                .resizable()
                .scaledToFit()
                .clipShape(.rect(cornerRadius: Radius.medium))
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .accessibilityLabel(GalleryCopy.name(item))
                .onTapGesture(count: 2) { quickLook = model.fileURL(item) }
        } else {
            Color.clear.frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    /// The prompt (a few lines; all of it can be selected), then the model and when it was made.
    private var caption: some View {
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
        guard let next = model.neighbor(of: item.id, step: offset) else { return .ignored }
        openDestination(.image(id: next.id))
        return .handled
    }
}
