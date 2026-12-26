#if os(macOS)
    import MarkdownEngine
    import SwiftUI

    extension View {
        /// The Markdown engine's headings for `document` as this page's outline rail: listed, followed, brought to the top.
        public func engineOutline(document: String) -> some View {
            modifier(EngineOutline(names: MarkdownEditorStyle.EventNames(document)))
        }
    }

    private struct EngineOutline: ViewModifier {
        let names: MarkdownEditorStyle.EventNames
        @State private var headings: [MarkdownOutlineHeading] = []
        @State private var reading = -1

        func body(content: Content) -> some View {
            content
                .onReceive(NotificationCenter.default.publisher(for: names.headings)) {
                    headings = $0.userInfo?["headings"] as? [MarkdownOutlineHeading] ?? []
                }
                .onReceive(NotificationCenter.default.publisher(for: names.reading)) {
                    reading = $0.userInfo?["location"] as? Int ?? -1
                }
                .onAppear { NotificationCenter.default.post(name: names.request, object: nil) }
                .outlineRail(outline, current: reading < 0 ? nil : String(reading), onSelect: reveal)
        }

        /// Each heading known by where its line starts.
        private var outline: Outline {
            Outline(headings.map { Outline.Heading(id: String($0.range.location), level: $0.level, title: $0.title) })
        }

        private func reveal(_ id: Outline.Heading.ID) {
            guard let heading = headings.first(where: { String($0.range.location) == id }) else { return }
            NotificationCenter.default.post(name: names.reveal, object: nil, userInfo: ["range": heading.range])
        }
    }
#endif
