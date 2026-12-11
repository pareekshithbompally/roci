import AppKit
import Client
import QuickLook
import SwiftUI
import UI

/// The Gallery (docs/plans/gallery.md): images as tiles, recordings as rows, under their days; Images | Audio switches.
public struct GalleryView: View {
    @Bindable var model: GalleryViewModel
    @Environment(\.openDestination) private var openDestination
    @State private var quickLook: URL?

    public init(model: GalleryViewModel) {
        self.model = model
    }

    public var body: some View {
        content
            .toolbar {
                ToolbarItem(placement: .principal) {
                    Picker(GalleryCopy.kindLabel, selection: $model.kind) {
                        ForEach(GalleryKind.allCases, id: \.self) { Text(GalleryCopy.kind($0)).tag($0) }
                    }
                    .pickerStyle(.segmented)
                    .labelsHidden()
                }
            }
            .task { await model.load() }
            .quickLookPreview($quickLook)
            .confirmationDialog(
                GalleryCopy.deleteQuestion,
                isPresented: Binding(get: { model.deleting != nil }, set: { if !$0 { model.deleting = nil } }),
                presenting: model.deleting
            ) { _ in
                Button(GalleryCopy.delete, role: .destructive) { Task { await model.confirmDelete() } }
            } message: { _ in
                Text(GalleryCopy.deleteMessage)
            }
    }

    @ViewBuilder private var content: some View {
        switch model.kind {
        case .image: images
        case .audio: recordings
        }
    }

    private var empty: ListNote {
        let note = GalleryCopy.empty(model.kind)
        return ListNote(note.title, systemImage: "photo.on.rectangle", message: note.message)
    }

    // MARK: Images

    private var images: some View {
        GridPage(
            count: GalleryCopy.count(model.total, kind: .image), phase: model.phase, empty: empty,
            noMatch: ListNote(GalleryCopy.noMatch), failure: model.failure, paging: model.paging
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
        .onCopyCommand { model.selected.flatMap { NSItemProvider(contentsOf: model.fileURL($0)) }.map { [$0] } ?? [] }
    }

    private func tile(_ item: GalleryItem) -> some View {
        ImageTile(
            url: model.tileURL(item), label: GalleryCopy.name(item), isSelected: model.selection.selectedId == item.id
        )
        .onTapGesture(count: 2) { open(item) }
        .onTapGesture { model.select(item.id) }
        .draggable(model.fileURL(item))
        .contextMenu { ImageActions(chatId: item.chatId, url: model.fileURL(item), quickLook: $quickLook) }
    }

    private func open(_ item: GalleryItem) {
        openDestination(.image(path: item.path))
    }

    // MARK: Recordings

    private var recordings: some View {
        ListPage(
            count: GalleryCopy.count(model.total, kind: .audio), columns: nil, phase: model.phase, empty: empty,
            noMatch: ListNote(GalleryCopy.noMatch), failure: model.failure, paging: model.paging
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
            guard let selected = model.selected, selected.deletable else { return .ignored }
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
                if let text = item.text { Button(GalleryCopy.copyText) { Clipboard.copy(text) } }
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
            RecordingActions(item: item, url: model.fileURL(item), quickLook: $quickLook) { model.deleting = item }
        }
        .onTapGesture(count: 2) { model.toggleDetails(item.id) }
        .onTapGesture { model.select(item.id) }
        .accessibilityAddTraits(.isButton)
    }
}

/// A recording's actions, the same in its ⋯ menu and its context menu: its words, its chat, the file's, then Delete.
struct RecordingActions: View {
    let item: GalleryItem
    let url: URL
    @Binding var quickLook: URL?
    let onDelete: () -> Void
    @Environment(\.openDestination) private var openDestination

    var body: some View {
        if let text = item.text {
            Button(GalleryCopy.copyText) { Clipboard.copy(text) }
        }
        if let chatId = item.chatId {
            Button(GalleryCopy.openChat) { openDestination(.chat(id: chatId)) }
        }
        Divider()
        FileMenuItems(url: url, quickLook: $quickLook)
        if item.deletable {
            Divider()
            Button(GalleryCopy.deleteEllipsis, role: .destructive, action: onDelete)
        }
    }
}

/// A Gallery image's actions, the same in a tile's context menu and on its page's ⋯ menu: its chat, then the file's.
struct ImageActions: View {
    /// The chat it came from, if any.
    let chatId: String?
    let url: URL
    @Binding var quickLook: URL?
    @Environment(\.openDestination) private var openDestination

    var body: some View {
        if let chatId {
            Button(GalleryCopy.openChat) { openDestination(.chat(id: chatId)) }
        }
        FileMenuItems(url: url, quickLook: $quickLook)
    }
}

#Preview("Gallery", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    Page(title: "Gallery") {
        GalleryView(model: GalleryViewModel(client: MockClient.demo()))
    }
}
