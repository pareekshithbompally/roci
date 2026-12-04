import Client
import SwiftUI
import UI

/// The chat model as the old app's native Mac menu: models under their provider's name, each one item with its logo,
/// its name and a grey line of what it can do, a check on the chosen one, models that need setup apart and greyed.
/// Locked once the chat has answered.
struct ModelPicker: View {
    let model: ChatViewModel

    var body: some View {
        SelectionMenu(selection: .saving(model.selectedModel ?? "", model.choose(value:))) { option in
            ForEach(model.modelChoices.groups, id: \.provider) { group in
                Section(group.title) {
                    ForEach(group.choices, id: \.value) { choice in
                        option(choice.value) { MenuOption(choice.label, facts: facts(choice), image: logo(choice)) }
                    }
                }
            }
            if !model.modelChoices.needsSetup.isEmpty {
                Section(String(localized: "Needs Setup")) {
                    ForEach(model.modelChoices.needsSetup, id: \.value) { choice in
                        option(choice.value) { MenuOption(choice.label, detail: choice.hint, image: logo(choice)) }
                            .disabled(true)
                    }
                }
            }
        } label: {
            HStack(spacing: Spacing.compact) {
                if let selected = model.selectedChoice {
                    LogoTile(BrandLogo.provider(selected.provider), size: IconSize.small)
                }
                Text(model.selectedChoice?.label ?? String(localized: "Choose a Model")).lineLimit(1)
            }
        }
        .buttonStyle(.chip)
        .menuIndicator(.visible)
        .fixedSize()
        .disabled(model.isModelLocked)
        .help(
            model.isModelLocked ? String(localized: "This chat keeps its model. Start a new chat to use another.") : "")
    }

    private func logo(_ choice: ModelChoice) -> Image {
        LogoTile.menuImage(BrandLogo.provider(choice.provider))
    }

    /// What the model takes in and can do, in the old app's order.
    private func facts(_ choice: ModelChoice) -> [String] {
        guard let profile = choice.profile else { return [] }
        var facts: [String] = []
        if profile.input.contains(.image) { facts.append(String(localized: "Vision")) }
        if profile.input.contains(.audio) { facts.append(String(localized: "Audio")) }
        if profile.input.contains(.pdf) { facts.append(String(localized: "PDF")) }
        if profile.tools { facts.append(String(localized: "Tools")) }
        if profile.reasoning { facts.append(String(localized: "Thinking")) }
        return facts
    }
}
