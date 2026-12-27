import SwiftUI

/// The app's colours: the old app's tokens, primitives then roles, each role with its light and dark value.
public enum Palette {
    // MARK: Grounds

    /// The page (chat, screens): white / grey-1100; on the iPhone the ground its lists stand on.
    #if os(iOS)
        public static let page = Color(platform: .systemGroupedBackground)
    #else
        public static let page = role(light: Grey.g50, dark: Grey.g1100)
    #endif
    /// The sidebar: a step below the page.
    public static let sidebar = role(light: Grey.deepLight, dark: Grey.g1200)
    /// Cards and the composer over the page.
    public static let raised = Color(platform: appKitRaised)
    /// The composer: solid, so nothing behind them shows through; set off the page by its ring and shadow.
    #if os(iOS)
        public static let bar = raised
    #else
        public static let bar = role(light: Grey.g50, dark: Grey.g1000)
    #endif
    /// Chips and key caps, on the page or on a raised ground.
    #if os(iOS)
        public static let layer2 = Color(platform: .systemGray5)
    #else
        public static let layer2 = role(light: Grey.g200, dark: Grey.g900)
    #endif
    public static let window = page
    /// A symbol tile's ground (`SymbolTile`), as the panes' art draws its own.
    public static let tileGround = layer2

    // MARK: Text

    public static let primaryText = Color(platform: appKitText)
    public static let secondaryText = Color(platform: appKitSecondaryText)
    public static let tertiaryText = Color(platform: appKitTertiaryText)
    /// A search's matched words (`HighlightedText`): the primary text, as the old app's ⌘K drew them.
    public static let matchText = primaryText
    /// The soft accent behind a search's matched words.
    public static let matchFill = Color(platform: noteHighlight)
    /// Words being heard (Read Aloud's sentence, a playing transcript's line; `markHeard`): the accent.
    public static let heardText = accent
    /// Their wash (`HeardWash`): the accent, lighter than a search's, so the two never read the same.
    public static let heardFill = role(
        light: Copper.c600.withAlphaComponent(0.14), dark: Copper.c400.withAlphaComponent(0.18))

    // MARK: Lines and states

    /// A logo tile's faint edge.
    public static let logoEdge = role(
        light: Grey.g1000.withAlphaComponent(0.1), dark: Grey.g50.withAlphaComponent(0.12))
    public static let hairline = role(light: Overlay.black(0.1), dark: Overlay.white(0.1))
    public static let separator = hairline
    /// A stronger line: a quote's rule.
    public static let strongHairline = role(light: Overlay.black(0.2), dark: Overlay.white(0.2))
    /// How much a line that reads as a link dims under the pointer (an inline disclosure's line).
    public static let hoverDim: Double = 0.8
    /// How much a row that can't be used dims.
    public static let disabledDim: Double = 0.5
    #if os(macOS)
        /// The row the pointer or the keys are on in a native menu, as macOS draws its own.
        static let menuSelection = Color(platform: .controlAccentColor)
        static let menuSelectedText = Color(platform: .selectedMenuItemTextColor)
    #endif
    /// A menu's switch (`NativeMenu`): its track when off, on the highlighted row, and its knob.
    static let menuSwitchOff = role(light: Overlay.black(0.15), dark: Overlay.white(0.15))
    static let menuSwitchSelectedOn = Color(platform: Overlay.white(0.5))
    static let menuSwitchSelectedOff = Color(platform: Overlay.white(0.25))
    static let menuSwitchKnob = Color(platform: Overlay.white(1))
    /// A hovered row or control.
    public static let fill = role(light: Overlay.black(0.04), dark: Overlay.white(0.06))
    public static let pressed = role(light: Overlay.black(0.08), dark: Overlay.white(0.1))
    /// Every key of the iPhone's keyboard, on iOS's own keyboard ground: as iOS's keys measure.
    static let key = role(light: Grey.g50, dark: Overlay.white(0.16))
    static let heldKey = role(light: Overlay.black(0.15), dark: Overlay.white(0.32))
    /// The letter that rises from a held key, over what is behind it.
    static let keyBubble = role(light: Grey.g50, dark: Grey.g700)
    /// A user's message: on the iPhone a card, as its lists' are; else `layer2`, which stands off the side pane too.
    #if os(iOS)
        public static let bubble = raised
    #else
        public static let bubble = layer2
    #endif
    public static let surface = raised
    /// The dim behind a floating panel (the palette).
    public static let scrim = role(light: Overlay.black(0.2), dark: Overlay.black(0.4))
    /// The bar shadow: a faint ring and a soft drop.
    public static let shadow = Color(platform: Overlay.black(0.25))
    public static let shadowRing = role(light: Overlay.black(0.08), dark: Overlay.white(0.12))
    /// A floating surface's soft drop (`floatingSurface`): lighter than a panel's, the ring does the edge.
    public static let floatShadow = role(light: Overlay.black(0.08), dark: Overlay.black(0.4))

    /// The text colour for something drawn outside SwiftUI (formulas), in one appearance.
    public static func textColor(dark: Bool) -> PlatformColor { dark ? Grey.g150 : Grey.g1100 }

    // MARK: AppKit roles (the system text view draws Markdown pages; the SwiftUI roles above are built from these)

    static let appKitText = appKitRole(light: textColor(dark: false), dark: textColor(dark: true))
    static let appKitSecondaryText = appKitRole(light: Grey.g700, dark: Grey.g500)
    static let appKitTertiaryText = appKitRole(light: Grey.g600, dark: Grey.g600)
    /// A link: the accent.
    static let appKitLink = appKitRole(light: Copper.c600, dark: Copper.c400)
    /// Cards and code blocks over the page (`raised`); on the iPhone its lists' own cards.
    #if os(iOS)
        static let appKitRaised = PlatformColor.secondarySystemGroupedBackground
    #else
        static let appKitRaised = appKitRole(light: Grey.g100, dark: Grey.g1000)
    #endif
    /// `role` for the system text view, light and dark as the role is.
    static func appKit(_ role: Color) -> PlatformColor { PlatformColor(role) }
    /// The soft accent on a PDF's page, which is white in dark mode too.
    static let paperHighlight = Copper.c600.withAlphaComponent(0.22)
    /// Highlighted words (`==text==`) and a search's matches: the soft accent.
    static let noteHighlight = appKitRole(
        light: paperHighlight, dark: Copper.c400.withAlphaComponent(0.3))

    // MARK: Brand

    /// The accent: copper-600 in light mode, copper-400 in dark.
    public static let accent = Color(platform: appKitLink)
    /// Symbols and text on the accent (a floating button).
    public static let onAccent = Color(platform: Grey.g50)
    /// The main action's ground (Send, Done, Get Started): the accent; on the iPhone the text's own black or white.
    #if os(iOS)
        public static let mainAction = primaryText
    #else
        public static let mainAction = accent
    #endif
    /// Symbols and text on it.
    public static let onMainAction = page
    /// The mark's lit port wing and shaded starboard wing.
    public static let shipLight = Color(platform: hex(0xE8925A))
    public static let shipShade = Color(platform: hex(0xA9461F))
    /// The landing glow's three layers: copper core, amber companion, copper wash.
    public static let glowCore = Color(platform: Copper.c500)
    public static let glowCompanion = Color(platform: Copper.c400)
    public static let glowWash = Color(platform: Copper.c600)
    /// The dot ground (`dotGround`): its dots at rest, and lit by its glow: a copper brighter than the accent.
    public static let dotRest = role(light: Overlay.black(0.12), dark: Overlay.white(0.1))
    public static let dotLit = role(light: Copper.c500, dark: Copper.c300)

    // MARK: Banner (an item page's ground, `PageBanner`)

    /// The banner's sweep, leading to trailing, already at the strength it is drawn: copper, coral, magenta, violet, blue.
    static let banner: [Color] = [
        bannerRole(light: 0xFFB27A, dark: 0xE0702C),
        bannerRole(light: 0xFF9A9E, dark: 0xE2405F),
        bannerRole(light: 0xF3A0DC, dark: 0xB32FAE),
        bannerRole(light: 0xC3A6FF, dark: 0x6B3DF0),
        bannerRole(light: 0x9CC4FF, dark: 0x2472EA),
    ]
    /// The line under a banner's title: the text, a touch back; secondary text is too faint on the colours.
    public static let bannerText = role(
        light: textColor(dark: false).withAlphaComponent(0.9), dark: textColor(dark: true).withAlphaComponent(0.9))

    private static func bannerRole(light: Int, dark: Int) -> Color {
        role(light: hex(light).withAlphaComponent(0.8), dark: hex(dark).withAlphaComponent(0.72))
    }

    // MARK: Offers (`OfferCard`): each kind's one colour beside the copper, the same as the accent in its drawing

    static let offerMeeting = role(light: hex(0x6B3DF0), dark: hex(0xAB8FFF))
    static let offerRoutine = role(light: hex(0x2472EA), dark: hex(0x6FABFF))
    static let offerApproval = role(light: hex(0xB32FAE), dark: hex(0xF07FDC))
    static let offerTodo = role(light: hex(0x14808A), dark: hex(0x45C9B8))
    static let offerRecording = role(light: hex(0xDD3F5B), dark: hex(0xFF7387))
    /// A tinted badge's ground: its colour at this strength (`NameBadge`).
    static let badgeTint: Double = 0.16

    // MARK: Horizon (dictation's voice line, tokens.css `--horizon-*`)

    /// Copper ribbons for your voice: low, mid and the hiss of "s" and "sh".
    public static let horizonLow = role(light: Copper.c600, dark: Copper.c400)
    public static let horizonMid = role(light: Copper.c400, dark: Sand.s300)
    public static let horizonHigh = role(light: Sand.s700, dark: Sand.s100)
    /// The line itself.
    public static let horizonLine = role(light: Copper.c600, dark: Copper.c200)
    /// Teal while the words are transcribed, and the core the waves gather into.
    public static let horizonWork = role(light: Teal.t600, dark: Teal.t500)
    public static let horizonWorkCore = role(light: Teal.t800, dark: Teal.t300)
    /// Sand ribbons while Roci speaks: low, mid, high and the line.
    public static let horizonSpeakLow = role(light: Sand.s700, dark: Sand.s300)
    public static let horizonSpeakMid = role(light: Copper.c400, dark: Sand.s100)
    public static let horizonSpeakHigh = role(light: Sand.s700, dark: Copper.c200)
    public static let horizonSpeakLine = role(light: Sand.s700, dark: Sand.s100)
    /// The silk ring while Roci thinks: its two teals, and the light along its middle threads.
    public static let horizonSilkDeep = role(light: Teal.silkInk, dark: Teal.silkDeep)
    public static let horizonSilk = role(light: Teal.silkMid, dark: Teal.silkBright)
    public static let horizonSilkSheen = role(light: Teal.silkSoft, dark: Teal.silkSheen)
    /// Red when transcription fails (danger solid).
    public static let horizonFail = Color(platform: Red.r600)

    // MARK: Status

    public static let recording = Color(platform: appKitRecording)
    /// Recording's red for AppKit drawing (the menu bar icon's dot).
    static let appKitRecording = appKitRole(light: Red.r600, dark: Red.r400)
    public static let failure = recording
    /// A quiet red ground for a cancel that throws work away (the voice pill's ✕), its glyph in `failure`.
    public static let failureTint = role(
        light: Red.r600.withAlphaComponent(Red.tintAlpha), dark: Red.r400.withAlphaComponent(Red.tintAlpha))
    public static let success = Color(platform: appKitSuccess)
    /// Success's green for AppKit drawing (the menu bar's status dots).
    static let appKitSuccess = appKitRole(light: hex(0x198B43), dark: hex(0x6BD586))
    public static let warning = role(light: hex(0xCB9F34), dark: hex(0xF2CF76))
    public static let info = role(light: Teal.t600, dark: Teal.t500)

    // MARK: Calendar (`WeekGrid`)

    /// Today's date and the current-time line, in the system's red as Calendar draws them.
    public static let today = Color(platform: .systemRed)
    /// The buttons behind an iPhone list row (`SwipeButton`): Delete in the system's red, the rest in its grey.
    static let swipeDelete = Color(platform: .systemRed)
    static let swipePlain = Color(platform: .systemGray)
    /// An event's ground: its calendar's colour at this strength, stronger while its popover is open.
    public static let eventFill: Double = 0.18
    public static let eventFillSelected: Double = 0.34
    /// The current-time line across the days that aren't today.
    public static let nowAcrossWeek: Double = 0.35

    /// A calendar's colour from EventKit (`#rrggbb`, sRGB); the accent when it has none.
    public static func calendar(_ hex: String?) -> Color {
        guard let hex, hex.hasPrefix("#"), let value = Int(hex.dropFirst(), radix: 16) else { return accent }
        return Color(platform: self.hex(value))
    }

    // MARK: File types (tokens.css `--file-*`, `FileTypeIcon`): a page is paper in both appearances

    public static let fileSheet = Color(platform: Grey.g100)
    /// A file page's folded corner and its edge.
    public static let fileFold = Color(platform: Grey.g400)
    public static let fileEdge = fileFold
    public static let filePDF = Color(platform: Red.r600)
    public static let fileMarkdown = Color(platform: Copper.c600)
    public static let fileText = Color(platform: Grey.g600)
    public static let fileCSV = Color(platform: hex(0x49C970))
    public static let fileJSON = Color(platform: hex(0xF6C251))

    // MARK: Code

    /// What a token in a code block is, for its colour.
    public enum SyntaxKind: CaseIterable, Sendable {
        case keyword, string, comment, number, type, function
    }

    /// A code token's colour, following the appearance (GitHub's syntax colours, as the old app's code blocks showed).
    public static func syntax(_ kind: SyntaxKind) -> Color { Color(platform: appKitSyntax(kind)) }

    /// A code token's colour for the highlighter, which draws outside SwiftUI; one instance per kind.
    static func appKitSyntax(_ kind: SyntaxKind) -> PlatformColor { appKitSyntaxRoles[kind] ?? appKitText }

    private static let appKitSyntaxRoles = Dictionary(
        uniqueKeysWithValues: SyntaxKind.allCases.map {
            ($0, appKitRole(light: syntaxColor($0, dark: false), dark: syntaxColor($0, dark: true)))
        })

    private static func syntaxColor(_ kind: SyntaxKind, dark: Bool) -> PlatformColor {
        switch kind {
        case .keyword: dark ? hex(0xFF7B72) : hex(0xCF222E)
        case .string: dark ? hex(0xA5D6FF) : hex(0x0A3069)
        case .comment: dark ? hex(0x8B949E) : hex(0x6E7781)
        case .number: dark ? hex(0x79C0FF) : hex(0x0550AE)
        case .type: dark ? hex(0xFFA657) : hex(0x953800)
        case .function: dark ? hex(0xD2A8FF) : hex(0x8250DF)
        }
    }

    /// Chart and graph series, in fixed order.
    public static let categories: [Color] = [
        0x3987E5, 0xD95926, 0x199E70, 0xC98500, 0xD55181, 0x0CA30C, 0x9085E9, 0xE66767,
    ].map { Color(platform: hex($0)) }

    /// What a graph's selection or search leaves unlit.
    public static let graphUnlit: Double = 0.18

    // MARK: Primitives

    private enum Grey {
        static let g50 = hex(0xFFFFFF)
        static let g100 = hex(0xFAFAFA)
        /// Dark mode's text: a touch under white, so light-on-dark strokes don't glow heavy.
        static let g150 = hex(0xEFEFEF)
        static let g200 = hex(0xF2F2F2)
        static let g400 = hex(0xDBDBDB)
        static let g500 = hex(0xAEAEAE)
        static let g600 = hex(0x808080)
        static let g700 = hex(0x5C5C5C)
        static let g900 = hex(0x2E2E2E)
        static let g1000 = hex(0x242424)
        static let g1100 = hex(0x161616)
        static let g1200 = hex(0x080808)
        /// Light mode's deep ground: grey-100 and grey-200 mixed.
        static let deepLight = hex(0xF6F6F6)
    }

    private enum Copper {
        static let c200 = hex(0xFBD7A4)
        static let c300 = hex(0xF4B76C)
        static let c400 = hex(0xE39B4A)
        static let c500 = hex(0xCF7440)
        static let c600 = hex(0xB4532A)
    }

    private enum Sand {
        static let s100 = hex(0xF3EBE0)
        static let s300 = hex(0xE8D5B5)
        static let s700 = hex(0x8C735C)
    }

    private enum Teal {
        static let t300 = hex(0xB5DDD7)
        static let t500 = hex(0x5CC2B4)
        static let t600 = hex(0x24796F)
        static let t800 = hex(0x1C5E57)
        /// The ring's silk, light and dark.
        static let silkInk = hex(0x107066)
        static let silkMid = hex(0x28988A)
        static let silkSoft = hex(0x60BEB0)
        static let silkDeep = hex(0x2E9C90)
        static let silkBright = hex(0x70D6C8)
        static let silkSheen = hex(0xE0FFF8)
    }

    private enum Red {
        static let r600 = hex(0xF1484F)
        static let r400 = hex(0xF17471)
        /// A red tint's strength over a ground.
        static let tintAlpha: CGFloat = 0.12
    }

    private enum Overlay {
        static func white(_ alpha: CGFloat) -> PlatformColor { PlatformColor(white: 1, alpha: alpha) }
        static func black(_ alpha: CGFloat) -> PlatformColor { PlatformColor(white: 0, alpha: alpha) }
    }

    /// A colour as a file has it.
    static func written(red: CGFloat, green: CGFloat, blue: CGFloat) -> PlatformColor {
        .srgb(red: red, green: green, blue: blue)
    }

    static func hex(_ value: Int) -> PlatformColor {
        .srgb(
            red: CGFloat((value >> 16) & 0xFF) / 255, green: CGFloat((value >> 8) & 0xFF) / 255,
            blue: CGFloat(value & 0xFF) / 255)
    }

    private static func role(light: PlatformColor, dark: PlatformColor) -> Color {
        Color(platform: appKitRole(light: light, dark: dark))
    }

    private static func appKitRole(light: PlatformColor, dark: PlatformColor) -> PlatformColor {
        .adaptive(light: light, dark: dark)
    }
}
