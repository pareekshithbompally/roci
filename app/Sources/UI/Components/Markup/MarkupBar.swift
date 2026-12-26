#if os(macOS)
    import SwiftUI

    /// The markup bar under a PDF's toolbar, as Preview's: pick a mark, add one, and what marks look like.
    public struct MarkupBar: View {
        private let markup: PDFMarkup
        @Environment(\.widthClass) private var widthClass

        public init(_ markup: PDFMarkup) {
            self.markup = markup
        }

        public var body: some View {
            // Where the four style menus don't fit, they are one.
            ViewThatFits(in: .horizontal) {
                row { styles }
                row { SettingsFold(markup: markup) }
            }
            .padding(.horizontal, widthClass.gutter)
            .padding(.vertical, Spacing.small)
            .background(Palette.page)
            .overlay(alignment: .bottom) { Divider() }
        }

        private func row(@ViewBuilder styles: () -> some View) -> some View {
            HStack(spacing: Spacing.medium) {
                HStack(spacing: Spacing.hairline) {
                    tool(.text, "character.cursor.ibeam", MarkupCopy.selectText)
                    tool(.select, "cursorarrow", MarkupCopy.select)
                }
                separator
                HStack(spacing: Spacing.hairline) {
                    tool(.draw, "scribble", MarkupCopy.draw)
                    shapes
                    tool(.textBox, "textformat", MarkupCopy.textBox)
                    tool(.note, "note.text", MarkupCopy.note)
                }
                separator
                HStack(spacing: Spacing.hairline) { styles() }
                Spacer(minLength: .zero)
                IconButton("xmark", help: MarkupCopy.done) {
                    markup.putAway()
                    markup.isBarShown = false
                }
            }
        }

        private var separator: some View { Divider().frame(height: IconSize.small) }

        private func tool(_ tool: MarkupTool, _ symbol: String, _ title: String) -> some View {
            let isOn = markup.tool == tool && !(tool == .text && markup.isHighlighting)
            return IconButton(symbol, help: title, tone: isOn ? .accent : .neutral) { markup.pick(tool) }
                .accessibilityAddTraits(isOn ? .isSelected : [])
        }

        private var shapes: some View {
            Menu {
                ForEach(MarkupShape.allCases, id: \.self) { shape in
                    Button {
                        markup.pick(.shape(shape))
                    } label: {
                        MenuOption(shape.title, systemImage: shape.symbol)
                    }
                }
                .systemIcons()
            } label: {
                BoxedSymbol(shape?.symbol ?? "square.on.circle")
            }
            .styleMenu(MarkupCopy.shapes, isOn: shape != nil)
        }

        private var shape: MarkupShape? {
            if case .shape(let shape) = markup.tool { shape } else { nil }
        }

        @ViewBuilder private var styles: some View {
            Menu {
                LineWidths(markup: markup)
            } label: {
                BoxedSymbol("lineweight")
            }
            .styleMenu(MarkupCopy.lineWidth)
            Menu {
                Inks(markup: markup, part: \.border)
            } label: {
                InkMark(ink: markup.look.border, isFill: false)
            }
            .styleMenu(MarkupCopy.border)
            Menu {
                Inks(markup: markup, part: \.fill)
            } label: {
                InkMark(ink: markup.look.fill, isFill: true)
            }
            .styleMenu(MarkupCopy.fill)
            Menu {
                TextSizes(markup: markup)
            } label: {
                BoxedSymbol("textformat.size")
            }
            .styleMenu(MarkupCopy.textSize)
        }
    }

    /// Every style in one menu, where the bar is narrow.
    private struct SettingsFold: View {
        let markup: PDFMarkup

        var body: some View {
            Menu {
                Menu(MarkupCopy.lineWidth) { LineWidths(markup: markup) }
                Menu(MarkupCopy.border) { Inks(markup: markup, part: \.border) }
                Menu(MarkupCopy.fill) { Inks(markup: markup, part: \.fill) }
                Menu(MarkupCopy.textSize) { TextSizes(markup: markup) }
            } label: {
                BoxedSymbol("paintpalette")
            }
            .styleMenu(MarkupCopy.style)
        }
    }

    private struct LineWidths: View {
        let markup: PDFMarkup

        var body: some View {
            let option = MenuChoice(selection: markup.style(\.lineWidth))
            ForEach(MarkupLook.lineWidths, id: \.self) { width in option(width) { MenuOption(MarkupCopy.points(width)) }
            }
        }
    }

    private struct TextSizes: View {
        let markup: PDFMarkup

        var body: some View {
            let option = MenuChoice(selection: markup.style(\.textSize))
            ForEach(MarkupLook.textSizes, id: \.self) { size in option(size) { MenuOption(MarkupCopy.points(size)) } }
        }
    }

    private struct Inks: View {
        let markup: PDFMarkup
        let part: WritableKeyPath<MarkupLook, MarkupInk?> & Sendable

        var body: some View {
            let option = MenuChoice(selection: markup.style(part))
            option(nil) { MenuOption(MarkupCopy.none, systemImage: "circle.slash") }
            ForEach(MarkupInk.allCases, id: \.self) { ink in
                option(ink) { MenuOption(ink.title, image: .swatch(ink.color)) }
            }
        }
    }

    /// The colour picked, in its menu's button: a ring for a border, a disc for a fill.
    private struct InkMark: View {
        let ink: MarkupInk?
        let isFill: Bool

        var body: some View {
            if let ink {
                let color = Color(ink.color)
                Circle().fill(isFill ? color : .clear)
                    .strokeBorder(
                        isFill ? Palette.hairline : color, lineWidth: isFill ? Spacing.pixel : Spacing.hairline
                    )
                    .frame(width: IconSize.glyphBox, height: IconSize.glyphBox)
            } else {
                BoxedSymbol("circle.slash")
            }
        }
    }

    extension PDFMarkup {
        /// One part of the look, for a menu: picking it restyles the selected mark and the next one.
        fileprivate func style<Value>(_ part: WritableKeyPath<MarkupLook, Value> & Sendable) -> Binding<Value> {
            Binding(
                get: { self.look[keyPath: part] }, set: { value in self.restyleMarks { $0[keyPath: part] = value } })
        }
    }

    extension View {
        /// A bar's menu, drawn as its icon buttons are.
        fileprivate func styleMenu(_ title: String, isOn: Bool = false) -> some View {
            menuStyle(.button)
                .buttonStyle(IconButtonStyle(tone: isOn ? .accent : .neutral))
                .menuIndicator(.hidden)
                .fixedSize()
                .help(title)
                .accessibilityLabel(title)
        }
    }

    #Preview("Markup bar", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
        VStack(spacing: Spacing.large) {
            MarkupBar(.preview)
            MarkupBar(.preview).frame(width: Layout.compactWidth / 2)
            Spacer()
        }
        .background(Palette.page)
    }
#endif
