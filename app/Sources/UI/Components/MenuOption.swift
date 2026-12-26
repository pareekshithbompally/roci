import SwiftUI

/// One item of a native menu.
public struct MenuOption: View {
    private let title: String
    private let detail: String?
    private let image: Image?

    public init(_ title: String, detail: String? = nil, image: Image? = nil) {
        self.title = title
        self.detail = detail
        self.image = image
    }

    public var body: some View {
        if let image {
            Label {
                Text(title)
            } icon: {
                image
            }
            .labelStyle(.titleAndIcon)
        } else {
            Text(title)
        }
        if let detail, !detail.isEmpty { Text(detail) }
    }

    /// An option led by an SF Symbol, drawn as a line glyph like every native menu's (docs/design-system.md, Row glyphs).
    public init(_ title: String, detail: String? = nil, systemImage: String) {
        self.init(title, detail: detail, image: .menuSymbol(systemImage))
    }

    /// Between the facts of one detail line, as the old app joined them.
    public nonisolated static let factSeparator = " · "
}

#Preview("Menu options") {
    Menu("Options") {
        MenuOption("Title only")
        MenuOption("With detail", detail: "A grey line under the title")
        MenuOption("With an image", image: Image(systemName: "sparkle"))
    }
    .fixedSize()
    .padding(Spacing.large)
    .background(Palette.page)
}
