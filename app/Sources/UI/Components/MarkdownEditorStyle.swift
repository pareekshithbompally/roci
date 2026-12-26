#if os(macOS)
    import AppKit
    import MarkdownEngine
    import MarkdownEngineLatex

    /// The Markdown engine's one configuration from the tokens, for `NotesEditor`.
    @MainActor enum MarkdownEditorStyle {
        /// The prose type every Markdown page is set in.
        static let font = Typography.appKitProse

        /// Notes `document` being written: it grows in the page's scroll and takes the Format commands sent to it alone.
        static func writing(_ document: String) -> MarkdownEditorConfiguration {
            MarkdownEditorConfiguration(
                theme: MarkdownEditorTheme(
                    bodyText: Palette.appKitText, mutedText: Palette.appKitSecondaryText,
                    disabledText: Palette.appKitTertiaryText, headingMarker: Palette.appKitTertiaryText,
                    link: Palette.appKitLink, incompleteLink: Palette.appKitLink,
                    findCurrentMatchHighlight: Palette.noteHighlight,
                    latexLightModeText: Palette.textColor(dark: false),
                    latexDarkModeText: Palette.textColor(dark: true),
                    strikethroughColor: Palette.appKitText, highlightColor: Palette.noteHighlight),
                services: MarkdownEditorServices(
                    wikiLinks: DocumentLinks(document: document), syntaxHighlighter: CodeHighlighter.shared,
                    latex: latex,
                    bus: bus(for: document)),
                headings: HeadingStyle(fontMultipliers: headingSizes.map { $0 / Typography.proseSize }),
                paragraph: ParagraphStyle(lineHeightExtraSpacing: Typography.proseLineSpacing),
                scrollers: .hidden,
                spellChecking: SpellCheckingPolicy(
                    continuousSpellChecking: true, grammarChecking: true,
                    automaticSpellingCorrection: NSSpellChecker.isAutomaticSpellingCorrectionEnabled,
                    automaticQuoteSubstitution: NSSpellChecker.isAutomaticQuoteSubstitutionEnabled),
                heightBehavior: .fitsContent,
                extensions: [HighlightExtension(), StrikethroughExtension()],
                directives: [ColorDirective()])
        }

        /// Links no words, but names its document: the engine keeps one editor across documents, and only a change of links
        /// makes it take the new document's requests.
        private struct DocumentLinks: WikiLinkResolver {
            let document: String

            func resolve(displayName: String, range: NSRange) -> WikiLinkResolution? { nil }
            func fingerprint() -> AnyHashable { document }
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

        /// One document's events: its headings, the one being read, a request for both; words to bring up, mark and unmark.
        struct EventNames {
            let headings, reading, request, reveal, mark, unmark: Notification.Name

            init(_ document: String) {
                let name = { (event: String) in Notification.Name("roci.markdown.event.\(event).\(document)") }
                (headings, reading, request) = (name("headings"), name("reading"), name("request"))
                (reveal, mark, unmark) = (name("reveal"), name("mark"), name("unmark"))
            }
        }

        private static func bus(for document: String) -> MarkdownEditorBus {
            let names = EventNames(document)
            var bus = MarkdownEditorBus.default
            bus.outlineDidChange = names.headings
            bus.readingHeadingDidChange = names.reading
            bus.revealHeading = names.reveal
            bus.outlineRequest = names.request
            bus.findScrollToRange = names.mark
            bus.findClearHighlights = names.unmark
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
#endif
