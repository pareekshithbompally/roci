import Client
import SwiftUI
import UI

/// The chat model chip and its shared model menu, ending with Thinking Level and the context line.
struct ModelPicker: View {
    let model: ChatViewModel

    @State private var isUsageOpen = false

    /// As wide as the model's name, which shortens only where there is no room for it.
    var body: some View {
        ViewThatFits(in: .horizontal) {
            menu.fixedSize()
            menu
        }
        .factsPopover(isPresented: $isUsageOpen, sections: usageSections)
    }

    private var menu: some View {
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
                if let identity = model.selectedIdentity { LogoTile(identity.logo, size: IconSize.small) }
                Text(model.modelTitle).lineLimit(1)
            }
            // On the label: on the menu it would replace every row's own.
            .help(model.onlyProvider?.reason ?? "")
        }
        .buttonStyle(.chip)
        .menuIndicator(.visible)
    }

    private var usageSections: [FactSection] {
        guard let usage = model.composer.usage else { return [] }
        return ContextRing.sections(usage, toolTokens: model.composer.tools?.tokensEachMessage)
    }
}
