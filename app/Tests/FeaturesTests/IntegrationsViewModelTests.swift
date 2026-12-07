import Client
import Foundation
import Testing

@testable import Features

@MainActor @Suite struct IntegrationsViewModelTests {
    /// Turning Reminders on without a list makes the app's list first and saves it with the switch; the agents switch
    /// adds the app only to agents it can be added to.
    @Test func remindersGetAListAndAgentsOnlyTheAvailableOnes() async {
        let client = MockClient()
        client.update { state in
            state.codingAgents = [
                CodingAgent(id: .claudeCode, installed: true, registration: .none, configPath: "~", available: true),
                CodingAgent(id: .codex, installed: false, registration: .none, configPath: "~", available: false),
            ]
        }
        let system = PreviewSystemServices()
        let model = IntegrationsViewModel(client: client, system: system)
        await model.load()

        await model.setEnabled(.reminders, true)
        let reminders = model.setting(.reminders)
        #expect(reminders.enabled)
        #expect(reminders.listId == system.lists.first { $0.title == system.identity.displayName }?.id)

        await model.setAgents(true)
        #expect(model.agents.first { $0.id == .claudeCode }?.registration == .current)
        #expect(model.agents.first { $0.id == .codex }?.registration == Registration.none)
    }
}
