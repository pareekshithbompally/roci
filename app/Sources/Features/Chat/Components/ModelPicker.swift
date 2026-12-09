import Client
import SwiftUI
import UI

/// The chat model, in the shared model menu: the chat's own once it has answered (locked), else the chat model setting.
struct ModelPicker: View {
    let model: ChatViewModel

    @Environment(\.widthClass) private var widthClass

    var body: some View {
        // The model's own name; a chat's model no longer offered keeps its id.
        let title = model.selectedChoice?.label ?? model.chatModel?.model ?? String(localized: "Choose a Model")
        ModelMenu(
            title: String(localized: "Model"),
            value: title,
            selection: model.selectedModel ?? "",
            groups: model.modelChoices.menuGroups(\.value),
            needsSetup: model.modelChoices.menuNeedsSetup(\.value),
            choose: model.choose(value:)
        ) {
            HStack(spacing: Spacing.compact) {
                if let identity = model.selectedIdentity { LogoTile(identity.logo, size: IconSize.small) }
                if widthClass == .regular { Text(title).lineLimit(1) }
            }
        }
        .buttonStyle(.chip)
        .menuIndicator(.visible)
        .fixedSize()
        .disabled(model.isModelLocked)
        .help(help)
    }

    private var help: String {
        guard model.isModelLocked else { return "" }
        return model.selectedChoice == nil
            ? String(localized: "This chat’s model isn’t available now. Start a new chat to use another.")
            : String(localized: "This chat keeps its model. Start a new chat to use another.")
    }
}
