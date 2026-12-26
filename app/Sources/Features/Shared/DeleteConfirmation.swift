import SwiftUI

extension View {
    /// Asks before deleting `item`, the one way every screen asks: `title` heads it, `message` says what goes, `action` is its button.
    func deleteConfirmation<Item>(
        _ item: Binding<Item?>, title: @escaping (Item) -> String, message: @escaping (Item) -> String,
        action: String = SharedCopy.delete, delete: @escaping (Item) -> Void
    ) -> some View {
        let heading = item.wrappedValue.map(title) ?? ""
        let isAsking = Binding(get: { item.wrappedValue != nil }, set: { if !$0 { item.wrappedValue = nil } })
        #if os(iOS)
            // An alert: iOS points a confirmation dialog at the view it is on, which here is the whole screen.
            return alert(heading, isPresented: isAsking, presenting: item.wrappedValue) { shown in
                Button(action, role: .destructive) { delete(shown) }
                Button(SharedCopy.cancel, role: .cancel) {}
            } message: { shown in
                Text(message(shown))
            }
        #else
            return confirmationDialog(heading, isPresented: isAsking, presenting: item.wrappedValue) { shown in
                Button(action, role: .destructive) { delete(shown) }
            } message: { shown in
                Text(message(shown))
            }
        #endif
    }
}
