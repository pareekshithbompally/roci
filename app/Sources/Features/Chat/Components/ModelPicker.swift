import Client
import SwiftUI
import UI

/// The chat model chip and its shared model menu, ending with Thinking Level and the context line.
struct ModelPicker: View {
    let model: ChatViewModel

    @Environment(\.widthClass) private var widthClass
    @State private var isUsageOpen = false

    var body: some View {
        ModelMenu(title: String(localized: "Model"), value: model.modelTitle) {
            ModelMenuItems(
                selection: model.selectedModel ?? "", groups: model.modelChoices.menuGroups(\.value),
                only: model.onlyProvider, choose: model.choose(value:)
            ) {
                if model.selectedChoice?.profile?.reasoning == true { ThinkingPicker(model: model) }
                if let usage = model.composer.usage {
                    Button {
                        isUsageOpen = true
                    } label: {
                        MenuOption(ContextRing.summary(usage), systemImage: "circle.dashed")
                    }
                }
            }
        } label: {
            HStack(spacing: Spacing.compact) {
                let identity = model.selectedIdentity
                if let identity { LogoTile(identity.logo, size: IconSize.small) }
                // Narrow, the logo stands for the name; with no model there is only the words.
                if widthClass == .regular || identity == nil { Text(model.modelTitle).lineLimit(1) }
            }
            // On the label: on the menu it would replace every row's own.
            .help(model.onlyProvider?.reason ?? "")
        }
        .buttonStyle(.chip)
        .menuIndicator(.visible)
        .fixedSize()
        .factsPopover(isPresented: $isUsageOpen, sections: usageSections)
    }

    private var usageSections: [FactSection] {
        guard let usage = model.composer.usage else { return [] }
        return ContextRing.sections(usage, toolTokens: model.composer.tools?.tokensEachMessage)
    }
}
