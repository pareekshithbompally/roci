import Client
import SwiftUI
import UI

/// The Thinking Level submenu in the model menu, each level with one line of what it means; for models that think.
struct ThinkingPicker: View {
    @Bindable var model: ChatViewModel

    var body: some View {
        SelectionMenu(
            String(localized: "Thinking Level"), value: label(model.reasoningEffort),
            selection: $model.reasoningEffort
        ) { option in
            ForEach(ReasoningEffort.allCases, id: \.self) { effort in
                option(effort) { MenuOption(label(effort), detail: meaning(effort)) }
            }
        } label: {
            MenuOption(
                String(localized: "Thinking Level"), detail: label(model.reasoningEffort),
                image: SymbolTile.menuImage(model.reasoningEffort == .none ? "lightbulb.slash" : "lightbulb"))
        }
    }

    private func label(_ effort: ReasoningEffort) -> String {
        switch effort {
        case .providerDefault: String(localized: "Default")
        case .none: String(localized: "Off")
        case .low: String(localized: "Low")
        case .medium: String(localized: "Medium")
        case .high: String(localized: "High")
        case .max: String(localized: "Max")
        }
    }

    private func meaning(_ effort: ReasoningEffort) -> String {
        switch effort {
        case .providerDefault: String(localized: "The model’s own setting")
        case .none: String(localized: "Answers right away")
        case .low: String(localized: "Fast and efficient")
        case .medium: String(localized: "Balanced depth")
        case .high: String(localized: "Extra thorough")
        case .max: String(localized: "Slowest, deepest")
        }
    }
}
