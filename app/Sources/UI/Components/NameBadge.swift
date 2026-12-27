import SwiftUI

/// Who or what a card, a row or a page is about: a person's initials in a circle, anything else's symbol in a square.
public struct NameBadge: View {
    public enum Mark: Hashable, Sendable {
        /// A person, by name.
        case person(String)
        case symbol(String)
    }

    public enum Size: Sendable {
        /// Beside a row's words, and a banner's faces.
        case row
        case card
        /// The page's own, on its banner.
        case banner

        var side: CGFloat {
            switch self {
            case .row: IconSize.large
            case .card: Control.medium
            case .banner: IconSize.banner
            }
        }

        var initials: TextStyle {
            switch self {
            case .row: Typography.badge
            case .card: Typography.label
            case .banner: Typography.title1
            }
        }

        var corner: CGFloat {
            switch self {
            case .row: Radius.small
            case .card: Radius.block
            case .banner: Radius.sheet
            }
        }
    }

    private let mark: Mark
    private let size: Size
    private let isOnBanner: Bool
    private let tint: Color?

    /// `isOnBanner`: glass, so the colours show through; anywhere else grey, or a wash of `tint`.
    public init(_ mark: Mark, size: Size = .card, isOnBanner: Bool = false, tint: Color? = nil) {
        self.mark = mark
        self.size = size
        self.isOnBanner = isOnBanner
        self.tint = tint
    }

    public var body: some View {
        if isOnBanner {
            glyph.glassEffect(.regular, in: shape)
        } else {
            glyph.background(tint?.opacity(Palette.badgeTint) ?? Palette.layer2, in: shape)
        }
    }

    private var glyph: some View {
        Group {
            switch mark {
            case .person(let name): Text(Self.initials(of: name)).font(size.initials)
            case .symbol(let symbol):
                Image(systemName: symbol)
                    .font(.system(size: size.side * Self.symbolShare, weight: SymbolWeight.line))
            }
        }
        .foregroundStyle(isOnBanner ? Palette.primaryText : tint ?? Palette.secondaryText)
        .frame(width: size.side, height: size.side)
        .accessibilityHidden(true)
    }

    private var shape: AnyShape {
        if case .person = mark { return AnyShape(.circle) }
        return AnyShape(.rect(cornerRadius: size.corner))
    }

    /// The first letters of a name's first and last words: "AO" for Ade Okafor, "S" for sam@crestline.com.
    static func initials(of name: String) -> String {
        let words = name.split(whereSeparator: \.isWhitespace)
        let ends = words.count > 1 ? [words.first, words.last] : [words.first]
        return ends.compactMap { $0?.first?.uppercased() }.joined()
    }

    private static let symbolShare: CGFloat = 0.4
}

#Preview("Name badges", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    HStack(spacing: Spacing.large) {
        ForEach([NameBadge.Mark.person("Ade Okafor"), .symbol("building.2")], id: \.self) { mark in
            NameBadge(mark, size: .row)
            NameBadge(mark)
            NameBadge(mark, size: .banner, isOnBanner: true)
        }
    }
    .padding(Layout.sectionGap)
    .background(Palette.page)
}
