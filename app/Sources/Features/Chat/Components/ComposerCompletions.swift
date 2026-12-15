import Client
import SwiftUI
import UI

/// What "@" and "/" offer by the composer: meetings and Knowledge files to add as context, saved prompts to write in.
struct ComposerCompletions: View {
    @Bindable var model: ChatViewModel

    var body: some View {
        ResultList(
            model.completionGroups, phase: model.completionPhase ?? .loaded, empty: note, noMatch: note,
            maxHeight: Layout.completionListMaxHeight, selection: $model.completionSelection, onChoose: model.choose
        ) { completion in
            if case .meeting(let meeting) = completion {
                Text(meeting.createdAt.formatted(.relative(presentation: .named)))
                    .font(Typography.callout)
                    .foregroundStyle(Palette.tertiaryText)
            }
        }
        .floatingSurface(cornerRadius: Radius.card)
    }

    private var note: ListNote {
        ListNote(String(localized: "No matches"))
    }
}

extension ChatViewModel.Completion: ResultItem {
    public var title: String {
        switch self {
        case .meeting(let meeting): meeting.title
        case .file(let file): file.name
        case .prompt(let prompt): prompt.name
        }
    }

    public var systemImage: String {
        switch self {
        case .meeting: SessionSymbol.meeting
        case .file(let file): SessionSymbol.of(mediaType: file.mediaType, isNote: file.isNote)
        case .prompt: "text.quote"
        }
    }
}
