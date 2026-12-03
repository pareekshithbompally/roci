import Client
import SwiftUI
import UI

/// The chat model menu, grouped by provider, with models that need setup apart. Locked once the chat has answered.
struct ModelPicker: View {
    let model: ChatViewModel

    var body: some View {
        Menu {
            ForEach(model.modelChoices.groups, id: \.provider) { group in
                Section(group.provider) {
                    ForEach(group.choices, id: \.value) { choice in
                        Button {
                            Task { await model.choose(model: choice) }
                        } label: {
                            if choice.value == model.selectedModel {
                                Label(choice.label, systemImage: "checkmark")
                            } else {
                                Text(choice.label)
                            }
                            if let facts = facts(choice) { Text(facts) }
                        }
                        .disabled(!choice.ready)
                    }
                }
            }
            if !model.modelChoices.needsSetup.isEmpty {
                Section("Needs Setup") {
                    ForEach(model.modelChoices.needsSetup, id: \.value) { choice in
                        Text(choice.label + (choice.hint.map { " — \($0)" } ?? ""))
                    }
                }
            }
        } label: {
            Text(model.selectedChoice?.label ?? String(localized: "Choose a Model"))
        }
        .menuStyle(.borderlessButton)
        .fixedSize()
        .disabled(model.isModelLocked)
        .help(
            model.isModelLocked ? String(localized: "This chat keeps its model. Start a new chat to use another.") : "")
    }

    private func facts(_ choice: ModelChoice) -> String? {
        guard let profile = choice.profile else { return nil }
        var facts: [String] = []
        if profile.input.contains(.image) { facts.append(String(localized: "Vision")) }
        if profile.input.contains(.audio) { facts.append(String(localized: "Audio")) }
        if profile.input.contains(.pdf) { facts.append("PDF") }
        if profile.tools { facts.append(String(localized: "Tools")) }
        if profile.reasoning { facts.append(String(localized: "Thinking")) }
        return facts.isEmpty ? nil : facts.joined(separator: " · ")
    }
}
