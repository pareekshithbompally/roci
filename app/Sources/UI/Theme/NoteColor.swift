/// A colour notes offer for text, written as `@color(name){…}`: the system's, which the engine draws in both appearances.
public enum NoteColor: String, CaseIterable, Sendable {
    case red, orange, yellow, green, blue, purple

    public var title: String {
        switch self {
        case .red: String(localized: "Red")
        case .orange: String(localized: "Orange")
        case .yellow: String(localized: "Yellow")
        case .green: String(localized: "Green")
        case .blue: String(localized: "Blue")
        case .purple: String(localized: "Purple")
        }
    }
}
