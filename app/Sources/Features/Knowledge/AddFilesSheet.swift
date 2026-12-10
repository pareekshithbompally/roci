import Client
import SwiftUI
import UI

/// The add sheet for PDFs and images: the files, and whether their pages are also searched as pictures.
struct AddFilesSheet: View {
    let model: KnowledgeViewModel
    let pending: KnowledgeViewModel.PendingAdd
    @State private var pictures: Bool

    init(model: KnowledgeViewModel, pending: KnowledgeViewModel.PendingAdd) {
        self.model = model
        self.pending = pending
        _pictures = State(initialValue: pending.allImages)
    }

    var body: some View {
        FormSheet(
            KnowledgeCopy.addTitle, action: KnowledgeCopy.addAction,
            onCancel: { model.pendingAdd = nil },
            onSubmit: { Task { await model.confirmAdd(pictures: pictures) } }
        ) {
            SettingsSection {
                ForEach(pending.files, id: \.url) { file in
                    SettingsRow(
                        file.url.lastPathComponent,
                        detail: file.url.isPDF ? KnowledgeCopy.pageCount(file.pictures) : nil
                    ) {
                        FileTypeIcon(name: file.url.lastPathComponent)
                    }
                }
            }
            SettingsSection(footer: KnowledgeCopy.picturesFootnote(model.pictureEstimate(pending.pictures))) {
                SettingsRow(KnowledgeCopy.pictures) {
                    Toggle(KnowledgeCopy.pictures, isOn: $pictures).settingsSwitch()
                }
            }
        }
    }
}
