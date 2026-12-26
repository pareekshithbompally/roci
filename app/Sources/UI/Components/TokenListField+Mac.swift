#if os(macOS)
    import AppKit
    import SwiftUI

    /// Several short texts typed as macOS's own tokens (Mail's To field): a comma or Return ends one.
    public struct TokenListField: NSViewRepresentable {
        @Binding private var tokens: [String]
        private let placeholder: String

        public init(_ placeholder: String, tokens: Binding<[String]>) {
            _tokens = tokens
            self.placeholder = placeholder
        }

        public func makeCoordinator() -> Coordinator { Coordinator(tokens: $tokens) }

        public func makeNSView(context: Context) -> NSTokenField {
            let field = NSTokenField()
            field.delegate = context.coordinator
            field.font = Typography.body.appKitFont()
            field.placeholderString = placeholder
            field.tokenStyle = .plainSquared
            field.isBezeled = true
            field.bezelStyle = .roundedBezel
            field.lineBreakMode = .byWordWrapping
            field.setContentHuggingPriority(.defaultLow, for: .horizontal)
            return field
        }

        public func updateNSView(_ field: NSTokenField, context: Context) {
            context.coordinator.tokens = $tokens
            // What is being typed is already in the field: set again, it would lose the caret.
            if Coordinator.read(field) != tokens { field.objectValue = tokens }
        }

        public func sizeThatFits(_ proposal: ProposedViewSize, nsView: NSTokenField, context: Context) -> CGSize? {
            guard let width = proposal.width, width.isFinite, let cell = nsView.cell else { return nil }
            let bounds = CGRect(x: .zero, y: .zero, width: width, height: .greatestFiniteMagnitude)
            return CGSize(width: width, height: cell.cellSize(forBounds: bounds).height)
        }

        @MainActor public final class Coordinator: NSObject, NSTokenFieldDelegate {
            fileprivate var tokens: Binding<[String]>

            fileprivate init(tokens: Binding<[String]>) { self.tokens = tokens }

            fileprivate static func read(_ field: NSTokenField) -> [String] { field.objectValue as? [String] ?? [] }

            public func controlTextDidChange(_ notification: Notification) { take(notification) }
            public func controlTextDidEndEditing(_ notification: Notification) { take(notification) }

            private func take(_ notification: Notification) {
                guard let field = notification.object as? NSTokenField else { return }
                tokens.wrappedValue = Self.read(field)
            }
        }
    }

    #Preview("Token list field", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
        @Previewable @State var names = ["Noor", "NK"]
        ContentCard {
            CardFact("Also called", names.formatted())
            CardFact("Also called") { TokenListField("Other names", tokens: $names) }
        }
        .padding(Layout.sectionGap)
        .background(Palette.page)
    }
#endif
