import AppKit
import MarkdownEngine
import MarkdownEngineLatex

/// The Markdown engine's one configuration from the tokens, for `NotesEditor` (writing) and `MarkdownReader` (reading).
@MainActor enum MarkdownEditorStyle {
    /// The prose type every Markdown page is set in.
    static let font = Typography.appKitProse

    /// Notes `document` being written: it grows in the page's scroll and takes the Format commands sent to it alone.
    static func writing(_ document: String) -> MarkdownEditorConfiguration {
        configuration(isEditable: true, heightBehavior: .fitsContent, bus: bus(for: document))
    }

    /// Markdown `document` read: its own scroll at the window's edge, the text in the page column, every mark hidden.
    static func reading(_ document: String) -> MarkdownEditorConfiguration {
        var reading = configuration(isEditable: false, heightBehavior: .scrolls, bus: outlineBus(for: document))
        reading.readingWidth = Layout.pageColumn
        reading.textInsets = TextInsets(horizontal: Layout.sectionGap, vertical: Layout.sectionGap)
        return reading
    }

    private static func configuration(
        isEditable: Bool, heightBehavior: MarkdownEditorConfiguration.HeightBehavior, bus: MarkdownEditorBus
    ) -> MarkdownEditorConfiguration {
        MarkdownEditorConfiguration(
            theme: MarkdownEditorTheme(
                bodyText: Palette.appKitText, mutedText: Palette.appKitSecondaryText,
                disabledText: Palette.appKitTertiaryText, headingMarker: Palette.appKitTertiaryText,
                link: Palette.appKitLink, incompleteLink: Palette.appKitLink,
                latexLightModeText: Palette.textColor(dark: false), latexDarkModeText: Palette.textColor(dark: true),
                strikethroughColor: Palette.appKitText, highlightColor: Palette.noteHighlight),
            services: MarkdownEditorServices(syntaxHighlighter: CodeHighlighter.shared, latex: latex, bus: bus),
            headings: HeadingStyle(fontMultipliers: headingSizes.map { $0 / Typography.proseSize }),
            paragraph: ParagraphStyle(lineHeightExtraSpacing: Typography.proseLineSpacing),
            scrollers: heightBehavior == .scrolls ? .vertical : .hidden,
            spellChecking: SpellCheckingPolicy(
                continuousSpellChecking: isEditable, grammarChecking: isEditable,
                automaticSpellingCorrection: NSSpellChecker.isAutomaticSpellingCorrectionEnabled,
                automaticQuoteSubstitution: NSSpellChecker.isAutomaticQuoteSubstitutionEnabled),
            heightBehavior: heightBehavior,
            extensions: [HighlightExtension(), StrikethroughExtension()],
            directives: [ColorDirective()])
    }

    /// Heading sizes by level: Title, Heading and Subheading as Apple Notes steps them, then the prose size.
    private static let headingSizes = [
        Typography.Size.title1, Typography.Size.title2, Typography.Size.title3, Typography.proseSize,
        Typography.proseSize, Typography.proseSize,
    ]

    /// Formulas drawn natively (SwiftMath), one renderer and its cache for every page.
    private static let latex = SwiftMathBridge()

    /// The request a command posts to notes `document`, when the engine has its own toggle for it.
    static func request(
        for command: MarkdownCommand, in document: String
    ) -> (name: Notification.Name, userInfo: [String: Int]?)? {
        let level: [String: Int]? =
            switch command {
            case .title: ["level": 1]
            case .heading: ["level": 2]
            case .subheading: ["level": 3]
            default: nil
            }
        return Request(command).map { (name($0, document), level) }
    }

    /// The engine's toggles the Format commands use.
    private enum Request: String {
        case bold, italic, strikethrough, highlight, code, heading, bulletedList, numberedList, quote

        init?(_ command: MarkdownCommand) {
            switch command {
            case .bold: self = .bold
            case .italic: self = .italic
            case .strikethrough: self = .strikethrough
            case .highlight: self = .highlight
            case .code: self = .code
            case .title, .heading, .subheading: self = .heading
            case .bulletedList: self = .bulletedList
            case .numberedList: self = .numberedList
            case .quote: self = .quote
            case .checklist, .table, .color: return nil
            }
        }
    }

    /// A request's name for one notes document, so only that editor answers it.
    private static func name(_ request: Request, _ document: String) -> Notification.Name {
        Notification.Name("roci.markdown.\(request.rawValue).\(document)")
    }

    /// The outline's events for one document: its headings, the one being read, a heading to bring up, a request.
    struct OutlineNames {
        let headings, reading, reveal, request: Notification.Name

        init(_ document: String) {
            let name = { (event: String) in Notification.Name("roci.markdown.outline.\(event).\(document)") }
            (headings, reading, reveal, request) = (name("headings"), name("reading"), name("reveal"), name("request"))
        }
    }

    private static func outlineBus(for document: String) -> MarkdownEditorBus {
        let names = OutlineNames(document)
        var bus = MarkdownEditorBus.default
        bus.outlineDidChange = names.headings
        bus.readingHeadingDidChange = names.reading
        bus.revealHeading = names.reveal
        bus.outlineRequest = names.request
        return bus
    }

    private static func bus(for document: String) -> MarkdownEditorBus {
        var bus = outlineBus(for: document)
        bus.applyBoldRequest = name(.bold, document)
        bus.applyItalicRequest = name(.italic, document)
        bus.applyStrikethroughRequest = name(.strikethrough, document)
        bus.applyHighlightRequest = name(.highlight, document)
        bus.applyInlineCodeRequest = name(.code, document)
        bus.applyHeadingRequest = name(.heading, document)
        bus.applyUnorderedListRequest = name(.bulletedList, document)
        bus.applyOrderedListRequest = name(.numberedList, document)
        bus.applyBlockquoteRequest = name(.quote, document)
        return bus
    }
}
