import Client
import SwiftUI
import UI

/// The thinking level as a native menu behind a bulb; shown only for models that think.
struct ThinkingPicker: View {
    @Bindable var model: ChatViewModel

    var body: some View {
        SelectionMenu(
            String(localized: "Thinking"), value: label(model.reasoningEffort), selection: $model.reasoningEffort
        ) { option in
            ForEach(ReasoningEffort.allCases, id: \.self) { effort in option(effort) { MenuOption(label(effort)) } }
        } label: {
            Image(systemName: model.reasoningEffort == .none ? "lightbulb.slash" : "lightbulb").fontWeight(
                SymbolWeight.line)
        }
        .buttonStyle(.chip)
        .menuIndicator(.hidden)
        .fixedSize()
        .help(String(localized: "Thinking: \(label(model.reasoningEffort))"))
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
}
