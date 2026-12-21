import SwiftUI
import UI

/// An artifact as a full page: the same content as the pane, its tabs and actions in the page's own toolbar.
public struct ArtifactPage: View {
    let model: ArtifactViewModel
    let path: String
    let onBack: () -> Void

    public init(model: ArtifactViewModel, path: String, onBack: @escaping () -> Void) {
        self.model = model
        self.path = path
        self.onBack = onBack
    }

    public var body: some View {
        ArtifactPane(model: model)
            .pageSurface(PageSurface(tabs: model.tabs, actions: model.actions(canOpenPage: false))) {
                model.perform($0)
            }
            .task(id: path) { await model.open(path: path) }
            .task { await model.follow() }
            // Deleted, here or anywhere: there is nothing left to show.
            .onChange(of: model.isLoaded && model.list.isEmpty) { _, isGone in
                if isGone { onBack() }
            }
    }
}
