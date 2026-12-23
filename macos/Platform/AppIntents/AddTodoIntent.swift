import AppIntents
import Foundation

/// Saves a to-do, leaving the window where it is.
struct AddTodoIntent: AppIntent {
    static let title: LocalizedStringResource = "Add To-Do"
    static let description = IntentDescription("Adds a to-do, with the day it's due if you give one.")
    static let supportedModes: IntentModes = .background

    @Parameter(title: "To-Do", requestValueDialog: "What do you need to do?")
    var text: String

    @Parameter(title: "Due", kind: .date)
    var due: Date?

    @Dependency private var session: AppSession

    static var parameterSummary: some ParameterSummary {
        Summary("Add \(\.$text) due \(\.$due)")
    }

    @MainActor func perform() async throws -> some IntentResult & ProvidesDialog {
        let shell = try await session.readyShell()
        guard try await shell.addTodo(text: text, due: due) else {
            throw $text.needsValueError("What do you need to do?")
        }
        return .result(dialog: "To-do added.")
    }
}
