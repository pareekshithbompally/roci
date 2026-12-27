import CoreGraphics

/// The app's fixed sizes (docs/design-system.md §4). Views take every width, height and offset from here.
public enum Layout {
    /// The reading column of chats and meetings: about 95 characters of prose a line.
    public static let chatColumn: CGFloat = 680
    /// Below this width a view is `WidthClass.compact` and its margins narrow (the side pane, a narrow window).
    public static let compactWidth: CGFloat = 560
    /// A facts popover's width (a reply's details, the context window).
    public static let factsPanelWidth: CGFloat = 300
    /// An item page's column: the chat's, so everything read is one width. The sidebar's screens take the wide one.
    public static let pageColumn: CGFloat = chatColumn
    public static let pageWideColumn: CGFloat = 1040
    /// A week grid (`WeekGrid`): an hour, the hour labels' gutter, the all-day row, an event's least height and edge.
    public static let weekHour: CGFloat = 48
    public static let weekGutter: CGFloat = 56
    public static let weekAllDayRow: CGFloat = 22
    public static let weekEventMinHeight: CGFloat = 18
    public static let weekEventEdge: CGFloat = 3
    /// The menu bar item's icon (`StatusItemIcon`): its height, and the recording dot's share of it and clear ring.
    public static let statusIconHeight: CGFloat = 17
    public static let recordingDotRatio: CGFloat = 0.34
    public static let recordingDotGap: CGFloat = 1.5
    /// A status dot in a menu row (the MCP server's).
    public static let menuDotSize: CGFloat = 8
    /// The list popover (`ListPopover`): its width, and its rows scrolling past six of the usual height.
    public static let listPopoverWidth: CGFloat = 340
    public static let listPopoverRowHeight: CGFloat = 54
    public static let listPopoverMaxHeight: CGFloat = listPopoverRowHeight * 6
    /// An item's details popover (`DetailsPopover`): its width, and the height its text scrolls in past.
    public static let detailsPopoverWidth: CGFloat = 340
    public static let detailsTextMaxHeight: CGFloat = 220
    /// A grid's tiles (`TileGrid`): as many of at least this width as fit; a compact width shows three a row.
    public static let tileMinWidth: CGFloat = 150
    public static let tileCompactColumns = 3
    /// An image a reply shows (`ImageTile`, natural shape): at most this wide, as the old app's.
    public static let replyImageWidth: CGFloat = 320
    /// The side, in points, an image page draws its picture at (`Thumbnails`); the view then fits it to the window.
    public static let imagePageSide: CGFloat = 1600
    /// The lines an image page's prompt shows under the picture; the rest is in its tooltip.
    public static let imageCaptionLines = 3
    /// Lines a follow-up suggestion may wrap to, so it reads whole.
    public static let suggestionLines = 2
    /// The page under the notes' text: a click there writes on (Apple Notes' page goes on below the words).
    public static let notesPageBelow: CGFloat = 240
    /// A page's row (`ItemRow`): one line from this width up, two below it; the places its fact and its when keep.
    public static let rowStacksBelow: CGFloat = 720
    public static let rowTwoLineHeight: CGFloat = 44
    /// The most of its title a row lays out, more than its line holds at any width.
    public static let rowTitleCharacters = 300
    public static let rowFactWidth: CGFloat = 148
    public static let rowWhenWidth: CGFloat = 136
    /// The title's part of the room it shares with its context (`RowShare`).
    public static let rowTitleShare: CGFloat = 2 / 3
    public static let rowEvenShare: CGFloat = 1 / 2
    /// Two columns on a wide page (`SplitColumns`): one above the other below this width; the gap, and the first one's share.
    public static let splitBelow: CGFloat = 840
    public static let splitGap: CGFloat = 40
    public static let splitLeadShare: CGFloat = 5 / 8
    /// An item page's banner (`PageBanner`): how far down its colours reach, faded out, and the scroll that puts it away.
    public static let bannerHeight: CGFloat = 233
    public static let bannerTravel: CGFloat = 110
    /// The faces a banner shows at its end, and the widest its title gets once it is in the toolbar.
    public static let bannerFaces = 5
    public static let bannerToolbarTitle: CGFloat = 200
    /// The same on a page too narrow for its tabs.
    public static let bannerToolbarTitleShort: CGFloat = 120
    /// A grid's cards (`CardGrid`): as many of at least this width as fit; the lines a card's words may take.
    public static let cardMinWidth: CGFloat = 260
    public static let cardLines = 2
    /// What a toolbar's title and actions take of the page's width, and what each tab needs of the rest; short of it the
    /// tabs are a menu, so macOS never hides an action behind ».
    public static let toolbarRoom: CGFloat = 400
    /// The window's buttons and the sidebar's toggle, over the page while the sidebar is hidden.
    public static let windowControlsRoom: CGFloat = 120
    public static let tabRoom: CGFloat = 75
    /// The label column of a card's facts (`CardFact`).
    public static let cardLabel: CGFloat = 84
    /// A graph (`GraphCanvas`): its margin, a node's radius from least to most central, and how far round it a click lands.
    public static let graphInset: CGFloat = 56
    public static let graphNodeRadius: ClosedRange<CGFloat> = 4...14
    public static let graphTapReach: CGFloat = 12
    /// How far a graph zooms, and the most characters of a node's name it draws.
    public static let graphZoom: ClosedRange<CGFloat> = 0.5...5
    public static let graphLabelCharacters = 28
    /// The side pane (`sidePane`) as it first opens: its share of the window, held between these; it drags from the least of them.
    public static let paneShare: CGFloat = 1 / 3
    public static let paneWidths: ClosedRange<CGFloat> = 320...480
    /// What stays beside a pane dragged wide: an artifact's chat its share of the window, any other page a dock's width.
    public static let artifactChatShare: CGFloat = 0.25
    public static let pageMinWidth: CGFloat = 568
    /// The side pane in a window as it first opens, for previews.
    public static let paneWidth: CGFloat = windowWidth * paneShare
    /// The main window as it first opens, and its smallest; it grows as the side pane opens where there is no room.
    public static let windowWidth: CGFloat = 1200
    public static let windowHeight: CGFloat = 780
    public static let windowMinWidth: CGFloat = 900
    public static let windowMinHeight: CGFloat = 600
    /// The side pane's title at its widest, leaving its control room at the narrowest pane.
    public static let paneTitleWidth: CGFloat = paneWidths.lowerBound - 2 * Layout.sectionGap - Control.small
    /// Preview canvases (#Preview traits) for whole columns and panes.
    public static let previewTall: CGFloat = 640
    public static let previewShort: CGFloat = 200
    public static let previewWindowWidth: CGFloat = 1100
    public static let previewWindowHeight: CGFloat = 720
    public static let previewPaneWidth: CGFloat = 720
    public static let previewPaneHeight: CGFloat = 560
    /// A settings pane's column.
    public static let settingsColumn: CGFloat = 560
    /// A QR code's side (`QRCode`): large enough for a phone at arm's length.
    public static let qrCodeSide: CGFloat = 220
    /// The camera's window in a sheet (`ScanWindow`), room for a code around its corners.
    public static let scanWindow: CGFloat = 300
    /// The corners that show where the code goes.
    static let viewfinderLine: CGFloat = 4
    /// A settings pane's art in its header.
    public static let paneArt: CGFloat = 64
    /// A text field in a settings row.
    public static let settingsField: CGFloat = 260
    /// A form sheet's width (Add Server, Add Model, Rename).
    public static let sheetWidth: CGFloat = 440
    /// The first-run setup, one size for all its steps.
    public static let onboardingWidth: CGFloat = 640
    public static let onboardingHeight: CGFloat = 560
    /// A model card: as wide as its content, between these.
    public static let modelCardMinWidth: CGFloat = 260
    public static let modelCardMaxWidth: CGFloat = 340
    /// A model card's tinted strip, and how far its logo hangs into the body below.
    public static let modelCardStrip: CGFloat = 52
    public static let modelCardLogoOverlap: CGFloat = 20
    /// A searchable list inside a sheet (Add Model).
    public static let sheetListHeight: CGFloat = 320
    /// A document edited in a sheet under its other fields (a skill's instructions).
    public static let sheetEditorHeight: CGFloat = 220
    /// A settings table, as macOS draws it: its headers, the space above and below the rows, a row.
    public static let tableHeader: CGFloat = 28
    public static let tableInset: CGFloat = 5
    public static let tableRow: CGFloat = 24
    public static let tableTwoLineRow: CGFloat = 40
    public static let tablePageRows = 10
    public static let tableSheetRows = 4
    /// A table's columns: a name or term, a short label (About), a date (Updated).
    public static let nameColumn: (min: CGFloat, ideal: CGFloat) = (100, 150)
    public static let labelColumn: (min: CGFloat, ideal: CGFloat) = (80, 110)
    public static let dateColumn: (min: CGFloat, ideal: CGFloat) = (70, 90)
    /// One short word (From), and a checkbox (On).
    public static let shortColumn: CGFloat = 44
    public static let checkColumn: CGFloat = 28
    /// A small chart (Analytics' requests card, a model's or use case's page); full ones use `chartHeight`.
    public static let smallChartHeight: CGFloat = 96
    /// A Most Used meter's width, and a chart legend's colour dot.
    public static let meterWidth: CGFloat = 120
    public static let legendDot: CGFloat = 8
    /// A tall form sheet's scrolling body (an MCP server, Advanced tuning).
    public static let tallSheetHeight: CGFloat = 512
    public static let sidebarMin: CGFloat = 220
    public static let sidebarIdeal: CGFloat = 260
    public static let sidebarMax: CGFloat = 360
    /// Pull to refresh (`glyphRefresh`): the pull that refreshes, the one that stretches the mark most, the mark, its climb.
    public static let refreshPull: CGFloat = 80
    public static let refreshFullStretch: CGFloat = 160
    public static let refreshMark: CGFloat = 32
    public static let refreshClimb: CGFloat = 260
    /// The row iOS gives a page's large title, under its bar.
    public static let largeTitle: CGFloat = 52
    /// The most a button grows with the text size, as the system's bar buttons stop growing.
    public static let controlGrowth: CGFloat = 1.5
    /// The composer's text: at least this tall, growing to `composerMaxLines`.
    public static let composerMinText: CGFloat = 36
    public static let composerMaxLines = 10
    /// The composer's controls under its text, with the room around them.
    public static let composerControls: CGFloat = Spacing.xSmall + Control.small + Spacing.small
    /// The composer while voice is on: one row, half its resting height.
    public static let voiceRow: CGFloat = Horizon.height
    /// A voice conversation's full view: its form's width, and the room its older turns fade out in.
    public static let voiceStageForm: CGFloat = 420
    public static let voiceStageFade: CGFloat = 96
    /// What "@" offers, floating by the composer: ten rows, or the page's room when that is less, then it scrolls.
    public static let pickerMaxHeight: CGFloat = Control.medium * 10 + Spacing.small * 2
    /// A native menu's switch rows, measured on macOS's own: one line, two lines, the text's and the highlight's insets.
    static let menuRow: CGFloat = 24
    static let menuTallRow: CGFloat = 36
    static let menuRowInset: CGFloat = 16
    static let menuSelectionInset: CGFloat = 5
    /// A switch row's icon, in the column macOS gives its own rows' icons, and the room after it.
    static let menuIconColumn: CGFloat = 13
    static let menuIconGap: CGFloat = 8
    /// A menu's switch, the small system switch's size.
    static let menuSwitch = CGSize(width: 44, height: 20)
    static let menuSwitchKnob = CGSize(width: 26, height: 16)
    public static let menuMinWidth: CGFloat = 240
    public static let menuMaxHeight: CGFloat = 420
    public static let paletteWidth: CGFloat = 576
    /// The palette's rows scroll past this height.
    public static let paletteHeight: CGFloat = 380
    /// The palette's search field row.
    public static let paletteField: CGFloat = 48
    /// The palette sits this far below the window's top.
    public static let paletteTop: CGFloat = 96
    /// The landing glow's square and blur.
    public static let glowSize: CGFloat = 352
    public static let glowBlur: CGFloat = 56
    /// The dictation HUD, a glass pill under the menu bar.
    public static let dictationHUDWidth: CGFloat = 168
    public static let dictationHUDWorkingWidth: CGFloat = 120
    public static let dictationHUDHeight: CGFloat = 32
    public static let dictationHUDTop: CGFloat = 8
    public static let dictationHUDLineScale = CGSize(width: 0.28, height: 0.6)
    /// The HUD's live words under the pill: this wide, their line this tall, this far below it.
    public static let dictationHUDTextWidth: CGFloat = 400
    public static let dictationHUDTextLine: CGFloat = 17
    public static let dictationHUDTextGap: CGFloat = 6
    /// The iPhone keyboard's rows, each with the gap round its keys; lower where the iPhone lies on its side.
    static let keyRows: CGFloat = 4
    static let keyRow: CGFloat = 52
    static let keyRowCompact: CGFloat = 38
    /// Half the gap between two keys.
    static let keyInset = CGSize(width: 3, height: 4.5)
    /// Letter keys to a row, and how many of them wide the others are: a key that acts, the third row's middle, return.
    static let keyColumns: CGFloat = 10
    static let keyWide: CGFloat = 1.5
    static let keyMiddle: CGFloat = 7
    static let keyReturn: CGFloat = 2
    /// The line over the keys that starts a dictation, and its ship's way off the top.
    static let launchLine: CGFloat = 48
    static let launchClimb: CGFloat = 72
    /// A user message is at most this share of the column wide (Claude: about 85%).
    public static let bubbleMaxShare: CGFloat = 0.85
    /// In a voice conversation's full view, less.
    public static let voiceBubbleMaxShare: CGFloat = 0.7
    /// The latest turns whose code is coloured before a chat shows: about a screenful.
    public static let preparedTurns = 4
    /// Lines long text shows before Show more (a sent message).
    public static let collapsedLines = 6
    /// A chip naming a meeting or file (a message's context, the composer's attachments): at most this wide.
    public static let chipMaxWidth: CGFloat = 160
    /// A quote's rule in a reply.
    public static let quoteRule: CGFloat = 3
    /// A reply's table: the narrowest and widest a column is set, and a prose character's usual width.
    public static let tableColumnMin: CGFloat = 112
    public static let tableColumnMax: CGFloat = 280
    public static let tableCharacterWidth: CGFloat = 7.5
    /// A list marker's column in a reply; the item's text starts after it and `Spacing.medium`, 32 pt in.
    public static let listMarker: CGFloat = 20
    /// Thinking still under way shows at most this tall, following its newest line.
    public static let thinkingMaxHeight: CGFloat = 144
    /// The light that runs round a working model's logo tile: its width, just outside the tile.
    public static let workingRing: CGFloat = 2
    /// How far content fades in below a scroll view's top bar and out above its bottom edge.
    public static let scrollFade: CGFloat = 24
    /// The conversation counts as at its end this close to the bottom (the jump-to-end button hides).
    public static let atBottomTolerance: CGFloat = 24
    /// A progress ring's stroke, and a key cap's least width.
    public static let ringLine: CGFloat = 2
    public static let keyCapMinWidth: CGFloat = 18
    public static let toolOutputMaxHeight: CGFloat = 200
    public static let chartHeight: CGFloat = 220
    /// A floating surface's shadow (`floatingSurface`): its blur and its drop.
    public static let floatShadowRadius: CGFloat = 12
    public static let floatShadowY: CGFloat = 4
    /// The room a sent question keeps above it, clear of the chat's top edge.
    public static let sentQuestionTop: CGFloat = 40
    /// Space between chat turns.
    public static let turnGap: CGFloat = 16
    public static let sectionGap: CGFloat = 24
    /// Placeholder rows standing in for a list's first page (about a screen's worth, never three thin lines).
    public static let placeholderRows = 8
    /// Placeholder rows under a list while its next page loads (the old app's three).
    public static let placeholderMoreRows = 3
    /// Placeholder rows standing in for one section (a settings list).
    public static let placeholderSectionRows = 6
    /// Placeholder tiles standing in for a grid's first page (`PlaceholderTiles`): three rows of the widest grid.
    public static let placeholderTiles = 18
    /// Placeholder tiles under a grid while its next page loads: one row of the widest grid.
    public static let placeholderMoreTiles = 6
    /// Placeholder turns above a chat while its older messages load.
    public static let placeholderOlderTurns = 2
    /// Placeholder turns standing in for a chat's or a transcript's first page, or under one while its next loads.
    public static let placeholderTurns = 3
    /// The lines standing in for text being written, each its share of the column, and a line's height.
    public static let placeholderLines: [CGFloat] = [1, 0.92, 0.55]
    public static let placeholderLine: CGFloat = 8
    /// A Markdown page's outline rail shows from this many headings.
    public static let outlineMinHeadings = 3
    /// The rail's top-level tick; each level below is `outlineTickStep` shorter.
    public static let outlineTickWidth: CGFloat = 16
    public static let outlineTickStep: CGFloat = 4
    public static let outlineTickHeight: CGFloat = 2
    public static let outlineTickGap: CGFloat = 6
    /// The rail's room from the edge; it shows only where the margin beside the reading column fits it.
    public static let outlineRailWidth: CGFloat = outlineTickWidth + 3 * Spacing.small
    /// The outline panel's width and tallest height before it scrolls.
    public static let outlinePanelWidth: CGFloat = 260
    public static let outlinePanelMaxHeight: CGFloat = 420
    /// The player in a page's dock: beside Ask, it fits the narrowest page (`pageMinWidth`).
    public static let dockPlayerWidth: CGFloat = 400
    /// A PDF note, open to write in.
    static let noteWidth: CGFloat = 240
    static let noteHeight: CGFloat = 120
    /// A find bar's field, at its widest.
    public static let findFieldWidth: CGFloat = 420
}
