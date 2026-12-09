import AppKit
import SwiftUI

/// The system search field (magnifier, clear button, Esc clears) for a sheet or panel with no toolbar to search in.
public struct SearchField: NSViewRepresentable {
    @Binding private var text: String
    private let prompt: String

    public init(_ prompt: String, text: Binding<String>) {
        self.prompt = prompt
        _text = text
    }

    public func makeNSView(context: Context) -> NSSearchField {
        let field = NSSearchField()
        field.placeholderString = prompt
        field.sendsSearchStringImmediately = true
        field.delegate = context.coordinator
        return field
    }

    public func updateNSView(_ field: NSSearchField, context: Context) {
        if field.stringValue != text { field.stringValue = text }
        context.coordinator.text = $text
    }

    public func makeCoordinator() -> Coordinator { Coordinator(text: $text) }

    /// Hands the field's words back as they are typed.
    public final class Coordinator: NSObject, NSSearchFieldDelegate {
        var text: Binding<String>

        init(text: Binding<String>) {
            self.text = text
        }

        public func controlTextDidChange(_ notification: Notification) {
            guard let field = notification.object as? NSSearchField else { return }
            text.wrappedValue = field.stringValue
        }
    }
}

#Preview("Search field", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    @Previewable @State var text = ""
    SearchField("Search models", text: $text)
        .padding(Layout.sectionGap)
        .background(Palette.page)
}
