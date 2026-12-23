import AppIntents
import Foundation

/// Opens a new chat with a question filled in; the user sends it.
struct AskQuestionIntent: AppIntent {
    static let title: LocalizedStringResource = "Ask a Question"
    static let description = IntentDescription("Opens a new chat with your question, ready to send.")
    static let supportedModes: IntentModes = .foreground

    @Parameter(title: "Question", requestValueDialog: "What do you want to ask?")
    var question: String

    @Dependency private var session: AppSession

    static var parameterSummary: some ParameterSummary {
        Summary("Ask \(\.$question)")
    }

    @MainActor func perform() async throws -> some IntentResult {
        let question = question.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !question.isEmpty else { throw $question.needsValueError("What do you want to ask?") }
        try await session.perform(.ask(question: question))
        return .result()
    }
}
