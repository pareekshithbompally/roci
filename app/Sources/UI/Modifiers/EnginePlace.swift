#if os(macOS)
    import MarkdownEngine
    import SwiftUI

    extension View {
        /// On the Markdown editor of `document`, whose words are `text`: goes to `place` each time it is opened there.
        public func enginePlace(_ place: DocumentPlace?, in text: String, document: String) -> some View {
            modifier(EnginePlace(place: place, text: text, names: MarkdownEditorStyle.EventNames(document)))
        }
    }

    private struct EnginePlace: ViewModifier {
        let place: DocumentPlace?
        let text: String
        let names: MarkdownEditorStyle.EventNames
        /// The editor's height, which grows in steps as a document is laid out.
        @State private var height: CGFloat = 0
        /// The place last gone to.
        @State private var shown: DocumentPlace?

        private struct Step: Equatable {
            let place: DocumentPlace?
            let height: CGFloat
        }

        func body(content: Content) -> some View {
            content
                .onGeometryChange(for: CGFloat.self) {
                    $0.size.height
                } action: {
                    height = $0
                }
                .task(id: Step(place: place, height: height)) { await show() }
                .onDisappear { post(names.unmark) }
        }

        /// Goes to the place once the height has settled: before that the page is too short to scroll there.
        private func show() async {
            guard height > 0, place != shown else { return }
            try? await Task.sleep(for: Motion.layoutRest)
            guard !Task.isCancelled else { return }
            shown = place
            post(names.unmark)
            guard let range = place?.quoteRange(in: text) else { return }
            post(names.mark, ["allRanges": [range], "currentIndex": 0])
            post(names.reveal, ["range": range])
        }

        private func post(_ name: Notification.Name, _ info: [String: Any]? = nil) {
            NotificationCenter.default.post(name: name, object: nil, userInfo: info)
        }
    }
#endif
