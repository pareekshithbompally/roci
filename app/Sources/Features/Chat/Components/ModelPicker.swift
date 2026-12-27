import Client
import SwiftUI
import UI

/// The chat model chip and its menu, ending with Thinking Level and the context line; an iPhone's is the logo alone.
struct ModelPicker: View {
    let model: ChatViewModel

    @State private var isUsageOpen = false
    @Environment(\.horizontalSizeClass) private var sizeClass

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
            LogoLabel(model.modelTitle, logo: model.selectedIdentity?.logo, showsName: sizeClass != .compact)
                // On the label: on the menu it would replace every row's own.
                .help(model.onlyProvider?.reason ?? "")
        }
        .buttonStyle(.chip)
        .menuIndicator(sizeClass == .compact ? .hidden : .visible)
    }

    private var usageSections: [FactSection] {
        guard let usage = model.composer.usage else { return [] }
        return ContextRing.sections(usage, toolTokens: model.composer.tools?.tokensEachMessage)
    }
}
