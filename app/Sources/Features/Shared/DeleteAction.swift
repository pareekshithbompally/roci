import SwiftUI
import UI

/// Delete, last of an item's actions wherever they show; its `action` asks first.
struct DeleteAction: View {
    let action: () -> Void

    var body: some View {
        ItemAction(SharedCopy.deleteEllipsis, systemImage: "trash", role: .destructive, action: action)
    }
}

#Preview("Delete action") {
    DeleteAction {}.padding(Spacing.large)
}
