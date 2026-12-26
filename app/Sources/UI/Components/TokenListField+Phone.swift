#if os(iOS)
    import SwiftUI

    /// Several short texts typed on one line, a comma between them: iOS has no token field of its own.
    public struct TokenListField: View {
        @Binding private var tokens: [String]
        private let placeholder: String
        @State private var typed: String

        public init(_ placeholder: String, tokens: Binding<[String]>) {
            _tokens = tokens
            self.placeholder = placeholder
            _typed = State(initialValue: tokens.wrappedValue.joined(separator: Self.separator))
        }

        public var body: some View {
            TextField(placeholder, text: $typed, axis: .vertical)
                .onChange(of: typed) { tokens = Self.read(typed) }
                .onChange(of: tokens) {
                    // What is being typed is already in the field: set again, it would lose the caret.
                    if Self.read(typed) != tokens { typed = tokens.joined(separator: Self.separator) }
                }
        }

        private static let separator = ", "

        private static func read(_ typed: String) -> [String] {
            typed.split(separator: ",").map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }.filter {
                !$0.isEmpty
            }
        }
    }

    #Preview("Token list field") {
        @Previewable @State var names = ["Noor", "NK"]
        TokenListField("Other names", tokens: $names)
            .padding(Spacing.large)
            .background(Palette.page)
    }
#endif
