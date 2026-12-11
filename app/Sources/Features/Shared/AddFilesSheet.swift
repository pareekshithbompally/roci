import Client
import SwiftUI
import UI

/// Files waiting on the add sheet: Knowledge's own (adding there keeps them), or a chat's (it asks whether to keep).
public struct PendingFiles: Identifiable, Sendable {
    public enum Purpose: Sendable {
        case knowledge, chat
    }

    public let id = UUID()
    public let purpose: Purpose
    /// Each file, with how many pictures it makes (a PDF's pages, one for an image).
    public let files: [(url: URL, pictures: Int)]

    public init(_ urls: [URL], purpose: Purpose) {
        self.purpose = purpose
        self.files = urls.map { ($0, $0.pictureCount) }
    }

    /// Every file is an image (a photo has no text to find it by): pictures start on.
    var allImages: Bool { files.allSatisfy { $0.url.isImage } }
    var canBePictured: Bool { files.contains { $0.url.canBePictured } }
}

/// The add sheet, the same for Knowledge and a chat: the files, whether a chat's are kept in Knowledge, and whether
/// pages are also searched as pictures.
struct AddFilesSheet: View {
    let pending: PendingFiles
    let onCancel: () -> Void
    let onAdd: (_ keep: Bool, _ pictures: Bool) -> Void
    @State private var keep = false
    @State private var pictures: Bool

    init(
        _ pending: PendingFiles, onCancel: @escaping () -> Void,
        onAdd: @escaping (_ keep: Bool, _ pictures: Bool) -> Void
    ) {
        self.pending = pending
        self.onCancel = onCancel
        self.onAdd = onAdd
        _pictures = State(initialValue: pending.allImages)
    }

    var body: some View {
        FormSheet(
            SharedCopy.addTitle(pending.purpose), action: SharedCopy.addAction(pending.purpose), onCancel: onCancel,
            onSubmit: { onAdd(keep, pictures) }
        ) {
            SettingsSection {
                ForEach(pending.files, id: \.url) { file in
                    SettingsRow(
                        file.url.lastPathComponent, detail: file.url.isPDF ? SharedCopy.pageCount(file.pictures) : nil
                    ) {
                        FileTypeIcon(name: file.url.lastPathComponent)
                    }
                }
            }
            if pending.purpose == .chat {
                SettingsSection(footer: SharedCopy.keepFootnote) {
                    SettingsRow(SharedCopy.keep) { Toggle(SharedCopy.keep, isOn: $keep).settingsSwitch() }
                }
            }
            if pending.canBePictured {
                SettingsSection(footer: SharedCopy.picturesFootnote) {
                    SettingsRow(SharedCopy.pictures) { Toggle(SharedCopy.pictures, isOn: $pictures).settingsSwitch() }
                }
            }
        }
    }
}
