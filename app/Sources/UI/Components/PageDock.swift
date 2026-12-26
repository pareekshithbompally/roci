import SwiftUI

/// A page's dock: one glass capsule holding its audio and Ask, the Format tools while writing.
struct PageDock: View {
    let audio: MeetingDock?
    /// The notes being written on the page (`WritingDocument`); nil while reading.
    let writing: String?
    /// Ask, when the page has a chat; nil leaves it out.
    let isAsking: Binding<Bool>?

    var body: some View {
        HStack(spacing: Spacing.small) {
            if let audio, !audio.isEmpty(compact: writing != nil) {
                audio.compact(writing != nil)
                DockDivider()
            }
            #if os(macOS)
                if let writing {
                    WritingTools(document: writing)
                    DockDivider()
                }
            #endif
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

/// Ask on the dock's own glass, never a pill in the pill: its mark in the accent, its word too while its chat is open.
private struct AskChip: View {
    @Binding var isOn: Bool

    var body: some View {
        Button {
            isOn.toggle()
        } label: {
            HStack(spacing: Spacing.xSmall) {
                Glyph.mark.view(style: .solid, tint: Palette.accent, size: IconSize.small)
                Text(String(localized: "Ask"))
            }
            .font(Typography.body)
            .foregroundStyle(isOn ? Palette.accent : Palette.primaryText)
            // Its whole word, whatever the player beside it takes.
            .fixedSize()
            .frame(minHeight: Control.small)
            .contentShape(.capsule)
        }
        .buttonStyle(.plain)
        .help(String(localized: "Ask"))
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

/// The hairline between the dock's groups.
struct DockDivider: View {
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
    /// The page's dock; until `isReady` it keeps its place unseen, so it never grows into its final shape.
    func dock(audio: MeetingDock?, isAsking: Binding<Bool>?, isReady: Bool) -> some View {
        modifier(PageDockPlacement(audio: audio, isAsking: isAsking, isReady: isReady))
    }

    /// Marks the page's notes as being written while `isWriting`, so its dock offers the Format tools.
    func writing(_ document: String, _ isWriting: Bool) -> some View {
        preference(key: WritingDocument.self, value: isWriting ? document : nil)
    }
}

/// The dock in the page's bottom safe area, so the page scrolls under its glass; it follows the page's writing.
private struct PageDockPlacement: ViewModifier {
    let audio: MeetingDock?
    let isAsking: Binding<Bool>?
    let isReady: Bool
    @State private var writing: String?

    func body(content: Content) -> some View {
        content
            .environment(\.fadesUnderDock, true)
            .onPreferenceChange(WritingDocument.self) { writing = $0 }
            .safeAreaInset(edge: .bottom, spacing: .zero) {
                PageDock(audio: audio, writing: writing, isAsking: isAsking)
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
                    audio: .init(.playing(AudioPlayback())), hasAsk: true))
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
