import SwiftUI

extension View {
    /// Keeps `isUp` true from when the screen's keyboard starts to show until it has gone; always false on the Mac.
    public func tracksKeyboard(_ isUp: Binding<Bool>) -> some View {
        #if os(macOS)
            self
        #else
            onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillShowNotification)) { _ in
                isUp.wrappedValue = true
            }
            .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardDidHideNotification)) { _ in
                isUp.wrappedValue = false
            }
        #endif
    }
}
