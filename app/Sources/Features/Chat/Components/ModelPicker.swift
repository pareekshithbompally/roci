import Client
import SwiftUI
import UI

/// The chat model as a native menu, as the old app had it on Mac: models under their provider's name, each with its
/// logo and what it can do, a check on the chosen one, models that need setup apart. Locked once the chat has
/// answered.
struct ModelPicker: View {
    let model: ChatViewModel

    var body: some View {
        Menu {
            ForEach(model.modelChoices.groups, id: \.provider) { group in
                Section(group.title) {
                    ForEach(group.choices, id: \.value) { choice in item(choice) }
                }
            }
            if !model.modelChoices.needsSetup.isEmpty {
                Section(String(localized: "Needs Setup")) {
                    ForEach(model.modelChoices.needsSetup, id: \.value) { choice in item(choice).disabled(true) }
                }
            }
        } label: {
            HStack(spacing: Spacing.compact) {
                if let selected = model.selectedChoice { LogoTile(BrandLogo.provider(selected.provider), size: IconSize.small) }
                Text(model.selectedChoice?.label ?? String(localized: "Choose a Model")).lineLimit(1)
            }
        }
        .menuStyle(.button)
        .buttonStyle(.chip)
        .menuIndicator(.visible)
        .fixedSize()
        .disabled(model.isModelLocked)
        .help(model.isModelLocked ? String(localized: "This chat keeps its model. Start a new chat to use another.") : "")
    }

    private func item(_ choice: ModelChoice) -> some View {
        Toggle(
            isOn: Binding(
                get: { choice.value == model.selectedModel },
                set: { _ in Task { await model.choose(model: choice) } })
        ) {
            Label {
                Text(choice.label)
                if let facts = facts(choice) ?? choice.hint { Text(facts) }
            } icon: {
                LogoTile.menuImage(BrandLogo.provider(choice.provider))
            }
        }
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
