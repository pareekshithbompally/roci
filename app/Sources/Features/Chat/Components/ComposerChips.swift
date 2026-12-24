import Client
import QuickLookThumbnailing
import SwiftUI
import UI

/// What the next message carries beside its words: Ask's page or an imported meeting, and files, each with its menu.
struct ComposerChips: View {
    let model: ChatViewModel
    /// What a file's menu offers, by its path and name, given how to take it out.
    let fileMenu: (_ path: String, _ name: String, _ remove: @escaping @MainActor () -> Void) -> [MenuEntry]
    /// Each file's thumbnail, made once by Quick Look, by path.
    @State private var thumbnails: [String: Image] = [:]

    var body: some View {
        ScrollView(.horizontal) {
            HStack(spacing: Spacing.small) {
                ForEach(model.attached) { item in
                    let reference = item.sent.reference
                    if reference.kind == .file {
                        chip(
                            item.title, symbol: item.symbol, path: reference.id,
                            menu: { fileMenu(reference.id, reference.label) { model.detach(item) } })
                    } else {
                        ContextChip(item.title, systemImage: item.symbol) { model.detach(item) }
                    }
                }
                ForEach(model.attachments, id: \.path) { file in
                    chip(
                        file.filename, symbol: SessionSymbol.of(mediaType: file.mediaType), path: file.path,
                        menu: { fileMenu(file.path, file.filename) { model.removeAttachment(file) } })
                }
            }
        }
        .scrollIndicators(.never)
        .task(id: paths) { await makeThumbnails() }
    }

    private func chip(
        _ name: String, symbol: String, path: String, menu: @escaping () -> [MenuEntry]
    ) -> some View {
        MenuButton(entries: menu) {
            ContextChip(name, systemImage: symbol, thumbnail: thumbnails[path])
        }
        .buttonStyle(.plain)
    }

    private var paths: [String] {
        model.attached.map(\.sent.reference).filter { $0.kind == .file }.map(\.id) + model.attachments.map(\.path)
    }

    /// Thumbnails for the files that have none yet, drawn by Quick Look off the main thread.
    private func makeThumbnails() async {
        let scale = NSScreen.main?.backingScaleFactor ?? 2
        for path in paths where thumbnails[path] == nil {
            let request = QLThumbnailGenerator.Request(
                fileAt: model.fileURL(of: path), size: CGSize(width: IconSize.small, height: IconSize.small),
                scale: scale, representationTypes: .thumbnail)
            if let made = try? await QLThumbnailGenerator.shared.generateBestRepresentation(for: request) {
                thumbnails[path] = Image(nsImage: made.nsImage)
            }
        }
    }
}
