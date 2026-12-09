import Client
import SwiftUI
import UI

/// The chat model chip and its shared model menu, ending with Thinking Level and the context line.
struct ModelPicker: View {
    let model: ChatViewModel

    @Environment(\.widthClass) private var widthClass
    @State private var isUsageOpen = false

    var body: some View {
        // The model's own name; a chat's model no longer offered keeps its id.
        let title = model.selectedChoice?.label ?? model.chatModel?.model ?? String(localized: "Choose a Model")
        ModelMenu(
            title: String(localized: "Model"),
            value: title,
            selection: model.selectedModel ?? "",
            groups: model.modelChoices.menuGroups(\.value),
            needsSetup: model.modelChoices.menuNeedsSetup(\.value),
            isLocked: model.isModelLocked,
            choose: model.choose(value:)
        ) {
            HStack(spacing: Spacing.compact) {
                if let identity = model.selectedIdentity { LogoTile(identity.logo, size: IconSize.small) }
                if widthClass == .regular { Text(title).lineLimit(1) }
            }
        } footer: {
            if model.selectedChoice?.profile?.reasoning == true { ThinkingPicker(model: model) }
            if let usage = model.composer.usage {
                Button {
                    isUsageOpen = true
                } label: {
                    MenuOption(ContextRing.summary(usage), image: SymbolTile.menuImage("circle.dashed"))
                }
            }
        }
        .buttonStyle(.chip)
        .menuIndicator(.visible)
        .fixedSize()
        .help(help)
        .factsPopover(isPresented: $isUsageOpen, sections: usageSections)
    }

    private var usageSections: [FactSection] {
        guard let usage = model.composer.usage else { return [] }
        return ContextRing.sections(usage, toolTokens: model.composer.tools?.tokensEachMessage)
    }

    private var help: String {
        guard model.isModelLocked else { return "" }
        return model.selectedChoice == nil
            ? String(localized: "This chat’s model isn’t available now. Start a new chat to use another.")
            : String(localized: "This chat keeps its model. Start a new chat to use another.")
    }
}
