import AppKit
import SwiftUI

/// A page's dock (docs/plans/page-dock.md): one glass capsule holding its audio and Ask, the Format tools while writing.
struct PageDock: View {
    let audio: MeetingDock?
    /// The notes being written on the page (`WritingDocument`); nil while reading.
    let writing: String?
    /// The page's own actions (a meeting's New To-do), beside Ask.
    var actions: [PageAction] = []
    /// Ask, when the page has a chat; nil leaves it out.
    let isAsking: Binding<Bool>?

    var body: some View {
        HStack(spacing: Spacing.small) {
            if let audio, !audio.isEmpty(compact: writing != nil) {
                audio.compact(writing != nil)
                DockDivider()
            }
            if let writing {
                FormatTools(document: writing)
                Button(String(localized: "Done"), systemImage: "checkmark") {
                    NSApp.keyWindow?.makeFirstResponder(nil)
                }
                .help(String(localized: "Done"))
                DockDivider()
            }
            ForEach(actions) { action in
                Button(action: action.action) {
                    Label {
                        Text(action.title)
                    } icon: {
                        action.glyph?.view(style: .line, tint: Palette.primaryText, size: IconSize.small)
                    }
                }
                .help(action.title)
            }
            if let isAsking { AskChip(isOn: isAsking) }
        }
        // One height on every page, whatever it holds, so every dock sits alike.
        .frame(height: Control.small)
        // The tools in the text's colour; Ask alone carries the accent.
        .tint(Palette.primaryText)
        .buttonStyle(.borderless)
        .labelStyle(.iconOnly)
        .padding(.horizontal, Spacing.medium)
        .padding(.vertical, Spacing.small)
        .glassEffect(.regular, in: .capsule)
        .frame(maxWidth: Layout.pageColumn)
        .motion(Motion.standard, value: writing)
    }
}

/// Ask in the dock, in the accent alone: its mark in the accent on the dock's glass, white on the accent while open.
private struct AskChip: View {
    @Binding var isOn: Bool

    var body: some View {
        Button {
            isOn.toggle()
        } label: {
            HStack(spacing: Spacing.xSmall) {
                // One colour: the accent, or white on the accent while its pane is open.
                Glyph.mark.view(style: .solid, tint: isOn ? Palette.onAccent : Palette.accent, size: IconSize.small)
                Text(String(localized: "Ask"))
            }
            .font(Typography.body)
            .foregroundStyle(isOn ? Palette.onAccent : Palette.primaryText)
            .padding(.horizontal, Spacing.small)
            .frame(minHeight: Control.small)
            .background(isOn ? Palette.accent : .clear, in: .capsule)
            .contentShape(.capsule)
        }
        .buttonStyle(.plain)
        .help(String(localized: "Ask"))
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

/// The Format commands in the dock as Table and four menus; short of room, the one Aa menu.
private struct FormatTools: View {
    let document: String

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: Spacing.small) {
                MarkdownCommandButton(.table, document: document)
                menu(String(localized: "Headings"), systemImage: "textformat.size") {
                    ForEach(MarkdownCommand.headings, id: \.self) { MarkdownCommandButton($0, document: document) }
                }
                menu(String(localized: "Lists"), systemImage: "list.bullet") {
                    ForEach(MarkdownCommand.blocks, id: \.self) { MarkdownCommandButton($0, document: document) }
                }
                menu(String(localized: "Text Color"), systemImage: "paintpalette") {
                    MarkdownColorItems(document: document)
                }
                menu(String(localized: "Text Style"), systemImage: "bold.italic.underline") {
                    ForEach(MarkdownCommand.inline, id: \.self) { MarkdownCommandButton($0, document: document) }
                }
            }
            MarkdownFormatMenu(document: document)
        }
        .menuStyle(.button)
        .menuIndicator(.visible)
    }

    private func menu(_ title: String, systemImage: String, @ViewBuilder items: () -> some View) -> some View {
        Menu {
            items().labelStyle(.titleAndIcon)
        } label: {
            Label(title, systemImage: systemImage)
        }
        .fixedSize()
        .help(title)
    }
}

/// The hairline between the dock's groups.
private struct DockDivider: View {
    var body: some View {
        Divider().frame(height: IconSize.small)
    }
}

/// The notes being written somewhere in a page (`NotesEditor`, while its text has the caret), for the page's dock.
struct WritingDocument: PreferenceKey {
    static let defaultValue: String? = nil

    static func reduce(value: inout String?, nextValue: () -> String?) {
        value = value ?? nextValue()
    }
}

extension View {
    /// The page's dock (drawn by `pageSurface`); until `isReady` it keeps its place unseen, so it never grows into its
    /// final shape.
    func dock(audio: MeetingDock?, actions: [PageAction], isAsking: Binding<Bool>?, isReady: Bool) -> some View {
        modifier(PageDockPlacement(audio: audio, actions: actions, isAsking: isAsking, isReady: isReady))
    }

    /// Marks the page's notes as being written while `isWriting`, so its dock offers the Format tools.
    func writing(_ document: String, _ isWriting: Bool) -> some View {
        preference(key: WritingDocument.self, value: isWriting ? document : nil)
    }
}

/// The dock in the page's bottom safe area, so the page scrolls under its glass; it follows the page's writing.
private struct PageDockPlacement: ViewModifier {
    let audio: MeetingDock?
    let actions: [PageAction]
    let isAsking: Binding<Bool>?
    let isReady: Bool
    @State private var writing: String?

    func body(content: Content) -> some View {
        content
            .onPreferenceChange(WritingDocument.self) { writing = $0 }
            .safeAreaInset(edge: .bottom, spacing: .zero) {
                PageDock(audio: audio, writing: writing, actions: actions, isAsking: isAsking)
                    .padding(.horizontal, Layout.sectionGap)
                    .padding(.vertical, Spacing.medium)
                    .opacity(isReady ? 1 : 0)
                    .allowsHitTesting(isReady)
                    // What the page loads lands at once: only what the person does (writing, Stop, Ask) animates.
                    .transaction(value: isReady) { $0.animation = nil }
            }
    }
}

#Preview("Page dock", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    Palette.page
        .pageSurface(
            PageSurface(
                dock: SurfaceDock(
                    audio: .init(.playing(AudioPlayback())),
                    actions: [SurfaceAction("new", title: "New To-do", systemImage: "plus")], hasAsk: true))
        ) { _ in }
}

#Preview("Page dock, writing", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    VStack {
        Spacer()
        PageDock(
            audio: MeetingDock(.playing(AudioPlayback()), onPause: {}, onResume: {}, onStop: {}, onSaveForLater: {}),
            writing: "preview", isAsking: .constant(false))
    }
    .padding(Layout.sectionGap)
    .background(Palette.page)
}
