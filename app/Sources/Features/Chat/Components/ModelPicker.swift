import Client
import SwiftUI
import UI

/// The chat model, in the shared model menu. Locked once the chat has answered.
struct ModelPicker: View {
    let model: ChatViewModel

    var body: some View {
        ModelMenu(
            title: String(localized: "Model"),
            value: model.selectedChoice?.label ?? String(localized: "Choose a Model"),
            selection: model.selectedModel ?? "",
            groups: model.modelChoices.menuGroups(\.value),
            needsSetup: model.modelChoices.menuNeedsSetup(\.value),
            choose: model.choose(value:)
        ) {
            HStack(spacing: Spacing.compact) {
                if let selected = model.selectedChoice {
                    LogoTile(BrandLogo.model(logo: selected.logo, maker: selected.maker), size: IconSize.small)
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
}
