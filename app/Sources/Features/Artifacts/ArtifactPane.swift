import Client
import SwiftUI
import UI

/// The artifact on screen: its running page, or its source to edit. The pane and the full page both show this.
public struct ArtifactPane: View {
    @Bindable var model: ArtifactViewModel

    public init(model: ArtifactViewModel) {
        self.model = model
    }

    public var body: some View {
        VStack(spacing: .zero) {
            if let failure = model.failure { FailureNote(failure).padding(Spacing.medium) }
            if let refusal = model.refusal {
                FailureNote(refusal, action: (title: ArtifactCopy.loadCurrent, run: model.loadCurrent))
                    .padding(Spacing.medium)
            }
            content
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Palette.page)
        .sheet(item: $model.editing) { DetailsSheet(model: model, details: $0) }
        .fileExporter(
            isPresented: Binding(get: { model.exporting != nil }, set: { if !$0 { model.exporting = nil } }),
            document: model.exporting, contentType: .html, defaultFilename: model.selected?.title
        ) { _ in model.exporting = nil }
        .deleteConfirmation(
            $model.deleting, title: ArtifactCopy.deleteQuestion, message: { _ in ArtifactCopy.deleteMessage }
        ) { artifact in Task { await model.delete(artifact) } }
    }

    @ViewBuilder private var content: some View {
        if let page = model.page {
            switch model.mode {
            case .preview:
                SandboxedWebView(page.shown, reloads: model.reloads, file: model.runtimeFile)
            case .code:
                SourceEditor(text: $model.draft, language: "html").padding(Spacing.medium)
                    .id(page.artifact.id)
            }
        } else if model.isLoaded {
            EmptyState(ArtifactCopy.none.title, systemImage: ArtifactCopy.symbol, message: ArtifactCopy.none.message)
        }
    }
}

/// Edit Details: the artifact's title, and its tags apart by commas.
private struct DetailsSheet: View {
    let model: ArtifactViewModel
    @State var details: ArtifactViewModel.Details
    private let saved: ArtifactViewModel.Details

    init(model: ArtifactViewModel, details: ArtifactViewModel.Details) {
        self.model = model
        saved = details
        _details = State(initialValue: details)
    }

    var body: some View {
        FormSheet(
            ArtifactCopy.details, action: ArtifactCopy.save,
            canSubmit: !details.title.trimmingCharacters(in: .whitespaces).isEmpty, isDirty: details != saved,
            failure: model.failure, onCancel: { model.editing = nil },
            onSubmit: { Task { await model.saveDetails(details) } }
        ) {
            TextField(ArtifactCopy.titleField, text: $details.title).textFieldStyle(.roundedBorder)
            TextField(ArtifactCopy.tagsField, text: $details.tags).textFieldStyle(.roundedBorder)
        }
    }
}

#Preview("ArtifactPane", traits: .fixedLayout(width: Layout.widePaneWidth, height: Layout.previewWindowHeight)) {
    let model = ArtifactViewModel(client: MockClient.demo())
    ArtifactPane(model: model).task { await model.open(chatId: "chat-launch") }
}
