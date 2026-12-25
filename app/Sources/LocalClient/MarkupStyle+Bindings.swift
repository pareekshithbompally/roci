import Bindings
import Client

extension TextMark {
    init(_ value: Bindings.TextMark) {
        self =
            switch value {
            case .yellow: .yellow
            case .green: .green
            case .blue: .blue
            case .pink: .pink
            case .purple: .purple
            case .underline: .underline
            case .strikethrough: .strikethrough
            }
    }
}

extension Bindings.TextMark {
    init(_ value: Client.TextMark) {
        self =
            switch value {
            case .yellow: .yellow
            case .green: .green
            case .blue: .blue
            case .pink: .pink
            case .purple: .purple
            case .underline: .underline
            case .strikethrough: .strikethrough
            }
    }
}

extension InkColor {
    init(_ value: Bindings.InkColor) {
        self =
            switch value {
            case .black: .black
            case .grey: .grey
            case .white: .white
            case .red: .red
            case .orange: .orange
            case .yellow: .yellow
            case .green: .green
            case .blue: .blue
            case .purple: .purple
            }
    }
}

extension Bindings.InkColor {
    init(_ value: Client.InkColor) {
        self =
            switch value {
            case .black: .black
            case .grey: .grey
            case .white: .white
            case .red: .red
            case .orange: .orange
            case .yellow: .yellow
            case .green: .green
            case .blue: .blue
            case .purple: .purple
            }
    }
}

extension MarkupStyle {
    init(_ style: Bindings.MarkupStyle) {
        self.init(
            textMark: TextMark(style.textMark), border: style.border.map(InkColor.init),
            fill: style.fill.map(InkColor.init), lineWidth: Int(style.lineWidth), textSize: Int(style.textSize))
    }
}

extension Bindings.MarkupStyle {
    init(_ style: Client.MarkupStyle) {
        self.init(
            textMark: .init(style.textMark), border: style.border.map(Bindings.InkColor.init),
            fill: style.fill.map(Bindings.InkColor.init), lineWidth: UInt32(style.lineWidth),
            textSize: UInt32(style.textSize))
    }
}
