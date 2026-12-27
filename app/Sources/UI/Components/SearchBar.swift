#if os(iOS)
    import SwiftUI

    /// A list's bottom bar: a field that searches it, and one round button beside it, where Home has its `AskBar`.
    public struct SearchBar<Action: View>: View {
        private let prompt: String
        @Binding private var query: String
        private let action: Action

        public init(_ prompt: String, query: Binding<String>, @ViewBuilder action: () -> Action) {
            self.prompt = prompt
            _query = query
            self.action = action()
        }

        public var body: some View {
            FieldBar {
                SearchField(prompt, text: $query, hasGround: false).modifier(BarField())
            } action: {
                action
            }
        }
    }

    #Preview("Search bar") {
        @Previewable @State var query = ""
        List { Text("Pick up the parcel before six.") }
            .safeAreaBar(edge: .bottom) {
                SearchBar("Search", query: $query) {
                    RoundButton(systemImage: "mic", role: .overlay, size: .bar, help: "Dictate") {}
                }
            }
    }
#endif
