import Client
import SwiftUI
import UI

/// What "@" and "/" offer above the composer's field: meetings to add as context, saved prompts to write in.
struct ComposerCompletions: View {
    let model: ChatViewModel

    var body: some View {
        ScrollViewReader { proxy in
            CappedScroll(maxHeight: Layout.completionListMaxHeight) {
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(Array(model.completions.enumerated()), id: \.element.id) { index, completion in
                        Button {
                            model.choose(completion)
                        } label: {
                            row(completion, isSelected: index == model.completionIndex)
                        }
                        .buttonStyle(.plain)
                        .id(index)
                    }
                }
            }
            .onChange(of: model.completionIndex) { _, index in proxy.scrollTo(index) }
        }
    }

    @ViewBuilder private func row(_ completion: ChatViewModel.Completion, isSelected: Bool) -> some View {
        switch completion {
        case .meeting(let meeting):
            Row(meeting.title, systemImage: SessionSymbol.meeting, isSelected: isSelected) {
                Text(meeting.createdAt.formatted(.relative(presentation: .named)))
                    .font(Typography.callout)
                    .foregroundStyle(Palette.tertiaryText)
            }
        case .prompt(let prompt):
            Row(prompt.name, systemImage: "text.quote", isSelected: isSelected)
        }
    }
}
