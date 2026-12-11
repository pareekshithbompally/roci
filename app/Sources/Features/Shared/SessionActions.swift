import Client
import SwiftUI

/// A chat's or a meeting's own actions, the same in Recents' context menu and on a chat's page: Rename, then Delete. The
/// shell owns both (each asks first: its title, or whether to delete).
struct SessionActions: View {
    let item: SessionItem
    let onRename: (SessionItem) -> Void
    let onDelete: (SessionItem) -> Void

    var body: some View {
        Button(SharedCopy.renameEllipsis) { onRename(item) }
        Divider()
        Button(SharedCopy.deleteEllipsis, role: .destructive) { onDelete(item) }
    }
}
