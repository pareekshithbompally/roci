import Client
import SwiftUI
import UI

/// What "@" offers, floating by the composer: the groups, a group's own rows, or what matches the words typed.
struct ReferencePicker: View {
    @Bindable var model: ReferencePickerViewModel
    /// The room there is for it: past that, or ten rows, it scrolls.
    let room: CGFloat
    let openSettings: (SettingsPane) -> Void

    var body: some View {
        ResultList(
            model.groups, phase: model.phase, header: header, empty: empty,
            noMatch: ListNote(String(localized: "No matches for “\(model.query)”")),
            maxHeight: min(Layout.pickerMaxHeight, room), selection: $model.selection, retry: model.retry,
            onChoose: model.choose, trailing: fact
        )
        .loadsMore(model.paging)
        .floatingSurface(cornerRadius: Radius.card)
    }

    private var header: ResultHeader? {
        guard let group = model.shownGroup else { return nil }
        guard model.canGoBack else { return ResultHeader(group.title) }
        return ResultHeader(group.title) { model.goBack() }
    }

    private var empty: ListNote {
        guard let group = model.shownGroup else { return ListNote(ReferenceGroup.recent.emptyTitle) }
        guard group == .skills else { return ListNote(group.emptyTitle) }
        return ListNote(
            group.emptyTitle,
            action: (title: String(localized: "Add a Skill…"), run: { openSettings(.personalization) }))
    }

    /// The one fact at a row's end: why it can't be used, that it records now, or when it is from.
    @ViewBuilder private func fact(_ option: ReferenceOption) -> some View {
        switch option {
        case .open: Image(systemName: "chevron.right").foregroundStyle(Palette.tertiaryText)
        case .use(let row, _):
            if let words = row.state.reason ?? (row.isLive ? String(localized: "Recording now") : nil)
                ?? row.at?.formatted(.relative(presentation: .named))
            {
                Text(words)
                    .font(Typography.callout)
                    // A greyed row dims its words too: they still have to be read.
                    .foregroundStyle(option.isEnabled ? Palette.tertiaryText : Palette.primaryText)
                    .fixedSize()
            }
        }
    }
}
