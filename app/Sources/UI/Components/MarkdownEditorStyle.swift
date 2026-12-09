import AppKit
import MarkdownEngine
import MarkdownEngineLatex

/// The Markdown engine's one configuration from the tokens, for `NotesEditor` (writing) and `MarkdownReader` (reading).
@MainActor enum MarkdownEditorStyle {
    /// The prose type every Markdown page is set in.
    static let font = Typography.appKitProse

    /// An editor that writes: it takes the Format commands.
    static let writing = configuration(isEditable: true)
    /// An editor that only reads: every mark hidden, no spelling marks.
    static let reading = configuration(isEditable: false)

    private static func configuration(isEditable: Bool) -> MarkdownEditorConfiguration {
        var configuration = MarkdownEditorConfiguration(
            theme: MarkdownEditorTheme(
                bodyText: Palette.appKitText, mutedText: Palette.appKitSecondaryText,
                disabledText: Palette.appKitTertiaryText, headingMarker: Palette.appKitTertiaryText,
                link: Palette.appKitLink, incompleteLink: Palette.appKitLink,
                latexLightModeText: Palette.textColor(dark: false), latexDarkModeText: Palette.textColor(dark: true),
                strikethroughColor: Palette.appKitText, highlightColor: Palette.noteHighlight),
            services: MarkdownEditorServices(
                syntaxHighlighter: CodeHighlighter.pages, latex: SwiftMathBridge(), bus: isEditable ? bus : .default),
            headings: HeadingStyle(fontMultipliers: headingSizes.map { $0 / Typography.proseSize }),
            paragraph: ParagraphStyle(lineHeightExtraSpacing: Typography.proseLineSpacing),
            scrollers: .hidden,
            heightBehavior: .fitsContent,
            extensions: [HighlightExtension(), StrikethroughExtension()],
            directives: [ColorDirective()])
        configuration.spellChecking = SpellCheckingPolicy(
            continuousSpellChecking: isEditable, grammarChecking: isEditable)
        return configuration
    }

    /// Heading sizes by level: Title, Heading and Subheading as Apple Notes steps them, then the prose size.
    private static let headingSizes = [
        Typography.Size.title1, Typography.Size.title2, Typography.Size.title3, Typography.proseSize,
        Typography.proseSize, Typography.proseSize,
    ]

    /// The request a command posts to the editor being written in, when the engine has its own toggle for it.
    static func request(for command: MarkdownCommand) -> (name: Notification.Name, userInfo: [String: Int]?)? {
        switch command {
        case .bold: (Request.bold, nil)
        case .italic: (Request.italic, nil)
        case .strikethrough: (Request.strikethrough, nil)
        case .highlight: (Request.highlight, nil)
        case .code: (Request.code, nil)
        case .title: (Request.heading, ["level": 1])
        case .heading: (Request.heading, ["level": 2])
        case .subheading: (Request.heading, ["level": 3])
        case .bulletedList: (Request.bulletedList, nil)
        case .numberedList: (Request.numberedList, nil)
        case .quote: (Request.quote, nil)
        case .checklist, .table, .color: nil
        }
    }

    /// The names the Format commands post; only an editor that writes listens.
    private enum Request {
        static let bold = Notification.Name("roci.markdown.bold")
        static let italic = Notification.Name("roci.markdown.italic")
        static let strikethrough = Notification.Name("roci.markdown.strikethrough")
        static let highlight = Notification.Name("roci.markdown.highlight")
        static let code = Notification.Name("roci.markdown.code")
        static let heading = Notification.Name("roci.markdown.heading")
        static let bulletedList = Notification.Name("roci.markdown.bulletedList")
        static let numberedList = Notification.Name("roci.markdown.numberedList")
        static let quote = Notification.Name("roci.markdown.quote")
    }

    private static let bus: MarkdownEditorBus = {
        var bus = MarkdownEditorBus.default
        bus.applyBoldRequest = Request.bold
        bus.applyItalicRequest = Request.italic
        bus.applyStrikethroughRequest = Request.strikethrough
        bus.applyHighlightRequest = Request.highlight
        bus.applyInlineCodeRequest = Request.code
        bus.applyHeadingRequest = Request.heading
        bus.applyUnorderedListRequest = Request.bulletedList
        bus.applyOrderedListRequest = Request.numberedList
        bus.applyBlockquoteRequest = Request.quote
        return bus
    }()
}
