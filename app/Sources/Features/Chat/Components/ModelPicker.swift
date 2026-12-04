import Client
import SwiftUI
import UI

/// The chat model chip and its menu: models by provider with what each can do, models that need setup apart.
/// Locked once the chat has answered.
struct ModelPicker: View {
    let model: ChatViewModel

    var body: some View {
        Chip(
            title: model.selectedChoice?.label ?? String(localized: "Choose a Model"),
            glyph: model.selectedChoice.map { .art(Art.logo(BrandLogo.provider($0.provider))) },
            help: model.isModelLocked
                ? String(localized: "This chat keeps its model. Start a new chat to use another.") : ""
        ) { close in
            ChoiceMenu(sections: sections, selected: model.selectedModel) { value in
                guard let choice = model.modelChoices.groups.flatMap(\.choices).first(where: { $0.value == value })
                else {
                    return
                }
                Task { await model.choose(model: choice) }
                close()
            }
        }
        .disabled(model.isModelLocked)
    }

    private var sections: [ChoiceMenu<String>.Section] {
        var sections = model.modelChoices.groups.map { group in
            ChoiceMenu<String>.Section(
                title: group.provider,
                items: group.choices.map { choice in
                    .init(
                        id: choice.value, title: choice.label, subtitle: facts(choice),
                        glyph: .art(Art.logo(BrandLogo.provider(choice.provider))), isEnabled: choice.ready)
                })
        }
        if !model.modelChoices.needsSetup.isEmpty {
            sections.append(
                .init(
                    title: String(localized: "Needs Setup"),
                    items: model.modelChoices.needsSetup.map { choice in
                        .init(
                            id: choice.value, title: choice.label, subtitle: choice.hint,
                            glyph: .art(Art.logo(BrandLogo.provider(choice.provider))), isEnabled: false)
                    }))
        }
        return sections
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
