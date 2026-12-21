import AppKit
import Client
import QuickLook
import SwiftUI
import UI

/// The Gallery: images as tiles, recordings and artifacts as rows, under their days; its tabs switch between them.
public struct GalleryView: View {
    @Bindable var model: GalleryViewModel
    @Environment(\.openDestination) private var openDestination
    @State private var quickLook: URL?

    public init(model: GalleryViewModel) {
        self.model = model
    }

    public var body: some View {
        content
            .pageSurface(
                PageSurface(
                    subtitle: GalleryCopy.count(model.total, kind: model.kind),
                    tabs: SurfaceTabs(
                        GalleryKind.allCases.map { .init($0.surfaceID, title: GalleryCopy.kind($0)) },
                        selected: model.kind.surfaceID),
                    actions: model.kind == .artifact && !model.tags.isEmpty ? [.filters([tagFilter])] : []),
                perform: perform
            )
            .task { await model.load() }
            .quickLookPreview($quickLook)
            .deleteConfirmation($model.deleting, title: GalleryCopy.deleteQuestion, message: GalleryCopy.deleteMessage)
        { item in
            Task { await model.delete(item) }
        }
    }

    @ViewBuilder private var content: some View {
        switch model.kind {
        case .image: images
        case .audio: recordings
        case .artifact: artifacts
        }
    }

    /// The Artifacts folder's filter: every tag, or all.
    private var tagFilter: SurfaceFilter {
        SurfaceFilter(
            "tag", title: GalleryCopy.tagFilter,
            options: [.init(Self.allTags, title: GalleryCopy.allTags)] + model.tags.map { .init($0, title: $0) },
            selected: model.tag ?? Self.allTags)
    }

    /// The filter's option for every tag; no tag is empty, so it is never one of them.
    private static let allTags = ""

    private func perform(_ event: SurfaceEvent) {
        switch event {
        case .tab(let id):
            if let kind = GalleryKind(surfaceID: id) { model.kind = kind }
        case .action(let id):
            if let picked = tagFilter.option(picked: id) { model.tag = picked == Self.allTags ? nil : picked }
        default:
            break
        }
    }

    private var empty: ListNote {
        let note = GalleryCopy.empty(model.kind)
        return ListNote(note.title, systemImage: "photo.on.rectangle", message: note.message)
    }

    // MARK: Images

    private var images: some View {
        GridPage(
            phase: model.phase, empty: empty,
            noMatch: ListNote(GalleryCopy.noMatch), failure: model.failure, paging: model.paging,
            place: model.place
        ) {
            ForEach(model.days) { day in
                PageGroup(day.title) {
                    TileGrid {
                        ForEach(day.items) { tile($0) }
                    }
                }
            }
        }
        .focusable()
        .focusEffectDisabled()
        .onKeyPress(.leftArrow) {
            model.move(-1); return .handled
        }
        .onKeyPress(.rightArrow) {
            model.move(1); return .handled
        }
        .onKeyPress(.return) {
            guard let selected = model.selected else { return .ignored }
            open(selected)
            return .handled
        }
        .onKeyPress(.space) {
            guard let selected = model.selected else { return .ignored }
            quickLook = model.fileURL(selected)
            return .handled
        }
        .onKeyPress(.delete) {
            guard let selected = model.selected else { return .ignored }
            model.deleting = selected
            return .handled
        }
        .onCopyCommand { model.selected.flatMap { NSItemProvider(contentsOf: model.fileURL($0)) }.map { [$0] } ?? [] }
    }

    private func tile(_ item: GalleryItem) -> some View {
        ImageTile(
            url: model.tileURL(item), label: GalleryCopy.name(item), isSelected: model.selection.selectedId == item.id
        )
        .onTapGesture(count: 2) { open(item) }
        .onTapGesture { model.select(item.id) }
        .draggable(model.fileURL(item))
        .contextMenu {
            GalleryActions(item: item, url: model.fileURL(item), quickLook: $quickLook) { model.deleting = item }
        }
    }

    private func open(_ item: GalleryItem) {
        openDestination(.image(path: item.path))
    }

    // MARK: Artifacts

    /// Title, then tags, the chat it came from, and when it was made.
    private static let columns = ListColumns(
        name: GalleryCopy.titleColumn, hasGlyph: true,
        columns: [
            .init(GalleryCopy.tagsColumn, width: Layout.listColumnBadge),
            .init(GalleryCopy.chatColumn, width: Layout.listColumnBadge),
            .init(GalleryCopy.made, width: Layout.listColumnRegular),
        ])

    private var artifacts: some View {
        ListPage(
            columns: Self.columns, phase: model.phase, empty: empty,
            noMatch: ListNote(GalleryCopy.noMatch), failure: model.failure, paging: model.paging,
            place: model.place
        ) {
            ForEach(model.days) { day in
                PageGroup(day.title) {
                    ForEach(day.items) { artifactRow($0) }
                }
            }
        }
        .focusable()
        .focusEffectDisabled()
        .onKeyPress(.upArrow) {
            model.move(-1); return .handled
        }
        .onKeyPress(.downArrow) {
            model.move(1); return .handled
        }
        .onKeyPress(.return) {
            guard let selected = model.selected else { return .ignored }
            openDestination(.artifact(path: selected.path))
            return .handled
        }
        .onKeyPress(.delete) {
            guard let selected = model.selected else { return .ignored }
            model.deleting = selected
            return .handled
        }
    }

    /// An artifact: a click opens its page; its menu opens its chat, shows its file or deletes it.
    private func artifactRow(_ item: GalleryItem) -> some View {
        ColumnRow(
            item.title ?? GalleryCopy.kind(.artifact), columns: Self.columns,
            isSelected: model.selection.selectedId == item.id
        ) {
            Image(systemName: ArtifactCopy.symbol).foregroundStyle(Palette.secondaryText)
        } cells: {
            Text(item.tags.joined(separator: ", "))
            Text(item.chatTitle ?? "")
            Text(item.createdAt.formatted(date: .omitted, time: .shortened))
        }
        .onTapGesture {
            model.select(item.id)
            openDestination(.artifact(path: item.path))
        }
        .contextMenu {
            ItemAction(GalleryCopy.open, systemImage: "arrow.up.forward") {
                openDestination(.artifact(path: item.path))
            }
            GalleryActions(item: item, url: model.fileURL(item), quickLook: $quickLook) { model.deleting = item }
        }
        .accessibilityAddTraits(.isButton)
    }

    // MARK: Recordings

    private var recordings: some View {
        ListPage(
            columns: nil, phase: model.phase, empty: empty,
            noMatch: ListNote(GalleryCopy.noMatch), failure: model.failure, paging: model.paging,
            place: model.place
        ) {
            ForEach(model.days) { day in
                PageGroup(day.title) {
                    ForEach(day.items) { row($0) }
                }
            }
        }
        .focusable()
        .focusEffectDisabled()
        .onKeyPress(.upArrow) {
            model.move(-1); return .handled
        }
        .onKeyPress(.downArrow) {
            model.move(1); return .handled
        }
        .onKeyPress(.return) {
            model.toggleSelectedDetails(); return .handled
        }
        .onKeyPress(.space) {
            model.playSelected(); return .handled
        }
        .onKeyPress(.delete) {
            guard let selected = model.selected else { return .ignored }
            model.deleting = selected
            return .handled
        }
        .onCopyCommand { model.selected?.text.map { [NSItemProvider(object: $0 as NSString)] } ?? [] }
    }

    /// A recording's details, as its ⓘ shows them: its words, player and where it came from.
    private func details(_ item: GalleryItem) -> RowDetails {
        RowDetails(
            isPresented: model.selection.details(of: item.id, close: model.closeDetails),
            toggle: { model.toggleDetails(item.id) }
        ) {
            DetailsPopover(text: item.text, highlight: model.spoken(in: item), facts: GalleryCopy.facts(item)) {
                AudioPlayerControls(model.playback)
            } actions: {
                GalleryActions(
                    item: item, url: model.fileURL(item), quickLook: $quickLook, onLeave: model.closeDetails
                ) { model.deleting = item }
            }
        }
    }

    /// A recording: play on the row; ⓘ, Return or a double-click shows its words, player and where it came from.
    private func row(_ item: GalleryItem) -> some View {
        AudioRow(
            item.text ?? GalleryCopy.kind(.audio), length: GalleryCopy.length(item),
            time: item.createdAt.formatted(date: .omitted, time: .shortened), playback: model.playback,
            isLoaded: model.loadedId == item.id, isSelected: model.selection.selectedId == item.id,
            onPlay: { Task { await model.play(item.id) } }, details: details(item)
        ) {
            GalleryActions(item: item, url: model.fileURL(item), quickLook: $quickLook) { model.deleting = item }
        }
        .onTapGesture(count: 2) { model.toggleDetails(item.id) }
        .onTapGesture { model.select(item.id) }
        .accessibilityAddTraits(.isButton)
    }
}

/// A Gallery item's actions, the same in its context menu, its ⋯ menu and its details.
struct GalleryActions: View {
    let item: GalleryItem
    let url: URL
    @Binding var quickLook: URL?
    /// Closes the details these show in, before an action leaves them.
    var onLeave: () -> Void = {}
    let onDelete: () -> Void
    @Environment(\.openDestination) private var openDestination

    var body: some View {
        if let text = item.text {
            CopyButton(text, title: GalleryCopy.copyText)
        }
        if let chatId = item.chatId {
            ItemAction(GalleryCopy.openChat, systemImage: "arrow.up.forward") {
                onLeave()
                openDestination(.chat(id: chatId))
            }
        }
        Section { FileMenuItems(url: url, quickLook: preview) }
        Section {
            DeleteAction {
                onLeave()
                onDelete()
            }
        }
    }

    /// Quick Look, the details closed before it opens.
    private var preview: Binding<URL?> {
        Binding(
            get: { quickLook },
            set: {
                onLeave(); quickLook = $0
            })
    }
}

#Preview("Gallery", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    Page(title: "Gallery") {
        GalleryView(model: GalleryViewModel(client: MockClient.demo()))
    }
}
