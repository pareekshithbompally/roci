import AppKit
import Client
import QuickLook
import SwiftUI
import UI

/// An image on its own page (from the Gallery or a chat): the picture, its prompt, model and facts, fitted to the window.
/// It pages through the folder's images: a swipe, ←→, or the ‹ › over its sides.
struct ImagePage: View {
    let model: GalleryViewModel
    /// The image it opened on: its app path, its asset's key.
    let path: String
    /// Back to where it was opened, once it is deleted.
    let onBack: () -> Void
    @Environment(\.openDestination) private var openDestination
    @State private var widthClass = WidthClass.regular
    @State private var quickLook: URL?
    /// The image Delete is asking about; its own question, as the page sits over the Gallery.
    @State private var deleting: GalleryItem?
    /// The image in view, once paged away from the first.
    @State private var shown: String?
    @State private var isHovered = false

    var body: some View {
        VStack(spacing: Spacing.large) {
            pager
            if let item = model.item(path: current) { caption(item) }
        }
        .padding(widthClass.gutter)
        .frame(maxWidth: Layout.pageWideColumn, maxHeight: .infinity)
        .frame(maxWidth: .infinity)
        .measuresWidthClass($widthClass)
        .task(id: path) { await model.find(path: path) }
        .onChange(of: current, initial: true) { _, current in model.viewing = current }
        .onDisappear { model.viewing = nil }
        .quickLookPreview($quickLook, in: pages.map(model.fileURL))
        .deleteConfirmation($deleting, title: GalleryCopy.deleteQuestion, message: GalleryCopy.deleteMessage) { item in
            Task {
                await model.delete(item)
                onBack()
            }
        }
        .focusable()
        .focusEffectDisabled()
        .onKeyPress(.leftArrow) { step(-1) }
        .onKeyPress(.rightArrow) { step(1) }
        .onKeyPress(.space) {
            quickLook = url
            return .handled
        }
        .pageSurface(surface) { event in
            if case .action(Action.openChat.rawValue) = event, let chatId = model.item(path: current)?.chatId {
                openDestination(.chat(id: chatId))
            }
        } accessory: {
            ShareLink(item: url) { Label(FileMenuItems.share, systemImage: "square.and.arrow.up") }
                .help(FileMenuItems.share)
            Menu {
                if let item = model.item(path: current) {
                    GalleryActions(item: item, url: url, quickLook: $quickLook) { deleting = item }
                }
            } label: {
                Label(GalleryCopy.more, systemImage: "ellipsis")
            }
            .help(GalleryCopy.more)
        }
    }

    /// The images side by side, one in view: a trackpad swipe pages, settling on the next as the system pages.
    private var pager: some View {
        ScrollView(.horizontal) {
            LazyHStack(spacing: .zero) {
                ForEach(pages, id: \.path) { item in
                    PagePicture(url: model.fileURL(item), label: GalleryCopy.name(item)) { quickLook = url }
                        .containerRelativeFrame(.horizontal)
                }
            }
            .scrollTargetLayout()
        }
        .scrollTargetBehavior(.paging)
        .scrollIndicators(.never)
        .scrollPosition(id: $shown)
        .overlay {
            let index = pages.firstIndex { $0.path == current }
            PagerArrows(
                isVisible: isHovered, canGoBack: (index ?? 0) > 0,
                canGoForward: index.map { $0 < pages.count - 1 } ?? false
            ) { _ = step($0) }
        }
        .onHover { isHovered = $0 }
        .onAppear { shown = path }
    }

    /// The images it pages through.
    private var pages: [GalleryItem] { model.pages(around: path) }

    /// The image in view.
    private var current: String { shown ?? path }

    /// The file on disk.
    private var url: URL { model.fileURL(path: current) }

    /// The page's chrome (docs/plans/page-surface.md): Open Chat when the image came from one; Share and ⋯ beside it.
    private var surface: PageSurface {
        let fromChat = model.item(path: current)?.chatId != nil
        return PageSurface(
            actions: fromChat
                ? [SurfaceAction(Action.openChat.rawValue, title: GalleryCopy.openChat, systemImage: "bubble.left")]
                : [])
    }

    /// The page's actions, by their ids in the surface.
    private enum Action: String {
        case openChat
    }

    /// ←→ and the ‹ ›: the next or previous image slides into view.
    private func step(_ offset: Int) -> KeyPress.Result {
        guard let index = pages.firstIndex(where: { $0.path == current }), pages.indices.contains(index + offset) else {
            return .ignored
        }
        withAnimation(Motion.standard) { shown = pages[index + offset].path }
        return .handled
    }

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
}

/// One image of the pager, as large as its page allows, in its own shape; a double-click opens it in Quick Look.
private struct PagePicture: View {
    let url: URL
    let label: String
    let onOpen: () -> Void
    @State private var picture: NSImage?

    var body: some View {
        Group {
            if let picture {
                Image(nsImage: picture)
                    .resizable()
                    .scaledToFit()
                    .clipShape(.rect(cornerRadius: Radius.medium))
                    .accessibilityLabel(label)
                    .onTapGesture(count: 2, perform: onOpen)
            } else {
                Color.clear
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .task(id: url) { picture = await Thumbnails.shared.image(of: url, side: Layout.imagePageSide) }
    }
}
