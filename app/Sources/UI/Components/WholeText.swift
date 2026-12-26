#if os(iOS)
    import SwiftUI

    /// All of a text, to read, select or copy: what a `BottomSheet` shows for a row or a message cut short.
    public struct WholeText: View {
        private let text: String

        public init(_ text: String) {
            self.text = text
        }

        public var body: some View {
            ScrollView {
                Text(text)
                    .font(Typography.prose)
                    .textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(Spacing.large)
            }
            .toolbar { ToolbarItem(placement: .topBarLeading) { CopyButton(text) } }
        }
    }

    #Preview("Whole text") {
        BottomSheet("Yesterday") {
            WholeText(String(repeating: "Ask Priya about the beta invite before Friday. ", count: 14))
        }
    }
#endif
