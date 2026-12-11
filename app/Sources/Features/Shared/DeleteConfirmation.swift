import SwiftUI

extension View {
    /// Asks before deleting `item`, the one way every screen asks: `title` heads it, `message` says what goes, and Delete
    /// runs `delete`; Cancel or Esc leaves it. Showing it is setting `item`.
    func deleteConfirmation<Item>(
        _ item: Binding<Item?>, title: @escaping (Item) -> String, message: @escaping (Item) -> String,
        delete: @escaping (Item) -> Void
    ) -> some View {
        confirmationDialog(
            item.wrappedValue.map(title) ?? "",
            isPresented: Binding(get: { item.wrappedValue != nil }, set: { if !$0 { item.wrappedValue = nil } }),
            presenting: item.wrappedValue
        ) { shown in
            Button(SharedCopy.delete, role: .destructive) { delete(shown) }
        } message: { shown in
            Text(message(shown))
        }
    }
}
