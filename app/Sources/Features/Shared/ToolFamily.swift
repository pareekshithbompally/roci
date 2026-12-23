import Foundation

/// Roci's own tools by what they do: how chat's Tools menu and a routine's form group them.
enum ToolFamily: CaseIterable {
    case roci, create, apple

    /// The family of the tool Rust knows as `key`; nil for web search, which stands alone.
    init?(key: String) {
        switch key {
        case "web_search": return nil
        case "roci_image", "roci_audio", "roci_chart", "roci_artifact": self = .create
        default: self = key.hasPrefix("apple_") ? .apple : .roci
        }
    }

    var name: String {
        switch self {
        case .roci: "Roci"
        case .create: String(localized: "Create")
        case .apple: String(localized: "Apple Apps")
        }
    }

    var symbol: String {
        switch self {
        case .roci: "square.grid.2x2"
        case .create: "wand.and.stars"
        case .apple: "apple.logo"
        }
    }
}
