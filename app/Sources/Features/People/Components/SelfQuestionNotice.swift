import Client
import SwiftUI
import UI

/// "Is this you?", over People and the Overview until it is answered or put off; nothing after.
struct SelfQuestionNotice: View {
    @Environment(\.selfQuestion) private var model
    @State private var isChoosing = false

    var body: some View {
        if let model, let question = model.question {
            notice(question.guess, model)
                .padding(.bottom, Layout.sectionGap)
                .sheet(isPresented: $isChoosing) {
                    EntityPicker(
                        title: PeopleCopy.whichIsYou, kind: PeopleShow.person.rawValue, client: model.client
                    ) { person in
                        isChoosing = false
                        if let person { answer(person, model) }
                    }
                }
        }
    }

    private func notice(_ guess: Entity?, _ model: SelfQuestionModel) -> UI.Notice {
        let message = model.failure ?? PeopleCopy.whyWhoYouAre
        guard let guess else {
            return Notice(
                PeopleCopy.whichIsYou, message: message, systemImage: Self.symbol,
                action: PageAction(PeopleCopy.chooseEllipsis) { isChoosing = true },
                secondaryAction: PageAction(SharedCopy.notNow, action: model.putOff))
        }
        return Notice(
            PeopleCopy.isThisYou(guess), message: message, systemImage: Self.symbol,
            action: PageAction(PeopleCopy.thatsMe) { answer(guess, model) },
            secondaryAction: PageAction(PeopleCopy.someoneElse, action: model.refuseGuess))
    }

    private static let symbol = "person.crop.circle.badge.questionmark"

    private func answer(_ person: Entity, _ model: SelfQuestionModel) {
        Task { await model.answer(person) }
    }
}
