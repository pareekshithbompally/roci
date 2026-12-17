import AppKit
import SwiftUI

/// One item of a native menu: an image, the title and an optional grey detail line under it, drawn by the system as one
/// item (one highlight, one click, its check). The title and image are a `Label` shown with its icon (macOS hides menu
/// icons otherwise) and the detail a second `Text`, which the system shows as the item's subtitle; inside a `Label`
/// the subtitle would be dropped (docs/design-system.md §5).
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
                // In the text's colour: a menu tints template images, else with the app's copper.
                image.tint(Palette.primaryText)
            }
            .labelStyle(.titleAndIcon)
        } else {
            Text(title)
        }
        if let detail, !detail.isEmpty { Text(detail) }
    }

    /// An option led by an SF Symbol, drawn as a line glyph like every native menu's (docs/design-system.md, Row glyphs).
    public init(_ title: String, detail: String? = nil, systemImage: String) {
        self.init(title, detail: detail, image: Self.lineSymbol(systemImage))
    }

    /// A template image, which the menu draws in the tint given.
    private static func lineSymbol(_ name: String) -> Image {
        guard let symbol = NSImage(systemSymbolName: name, accessibilityDescription: nil) else {
            return Image(systemName: name)
        }
        symbol.isTemplate = true
        return Image(nsImage: symbol)
    }

    /// An option whose detail line lists `facts` in order (Vision · Tools · Thinking).
    public init(_ title: String, facts: [String], image: Image? = nil) {
        self.init(title, detail: facts.joined(separator: Self.factSeparator), image: image)
    }

    /// Between the facts of one detail line, as the old app joined them.
    public nonisolated static let factSeparator = " · "
}

#Preview("Menu options") {
    Menu("Options") {
        MenuOption("Title only")
        MenuOption("With detail", detail: "A grey line under the title")
        MenuOption("With facts", facts: ["Vision", "Tools"], image: Image(systemName: "sparkle"))
    }
    .fixedSize()
    .padding(Spacing.large)
    .background(Palette.page)
}
