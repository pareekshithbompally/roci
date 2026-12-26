#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// Settings › You: the user's own card, as People shows it; blank fields to fill in until there is one.
    struct SelfCardView: View {
        @Bindable var model: EntityViewModel
        @Environment(\.openDestination) private var openDestination

        var body: some View {
            DestinationPage(failure: model.failure, isLoading: model.isOpening) {
                VStack(alignment: .leading, spacing: Layout.sectionGap) {
                    VStack(alignment: .leading, spacing: .zero) {
                        SelfQuestionNotice()
                        ProfileCard(detail: model.detail, isSelf: true, editor: model.editor)
                    }
                    Text(PeopleCopy.whyYourCard).font(Typography.callout).foregroundStyle(Palette.secondaryText)
                    if let id = model.detail?.entity.id {
                        Button(PeopleCopy.showYourPage) { openDestination(.entity(id: id)) }.buttonStyle(.textLink)
                    }
                }
            }
            .measuresWidthClass()
            .pageSurface(surface) { event in
                guard case .action(let id) = event else { return }
                _ = model.editor.perform(id, on: model.detail, isSelf: true)
            }
        }

        private var surface: PageSurface {
            let detail = model.detail
            return PageSurface(
                banner: PageBanner(
                    title: detail?.entity.name ?? PeopleCopy.you,
                    line: detail.map { PeopleCopy.line($0, isSelf: true) } ?? PeopleCopy.yourCard,
                    badge: detail.map { .of($0.entity) } ?? .symbol(SettingsPane.you.systemImage)),
                actions: model.isOpening ? [] : model.editor.actions(canCancel: detail != nil))
        }
    }

    #Preview("Your card", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
        let model = EntityViewModel(client: MockClient.demo(), id: nil)
        Page(title: "You") { SelfCardView(model: model) }.task { await model.follow() }
    }
#endif
