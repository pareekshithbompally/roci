import Client
import SwiftUI
import UI

/// The thinking level, as a bulb that opens its menu; shown only for models that think.
struct ThinkingPicker: View {
    @Bindable var model: ChatViewModel

    var body: some View {
        ComposerChip(
            title: nil, systemImage: model.reasoningEffort == .none ? "lightbulb.slash" : "lightbulb",
            help: String(localized: "Thinking: \(label(model.reasoningEffort))")
        ) { close in
            ChoiceMenu(
                sections: [
                    .init(
                        title: String(localized: "Thinking"),
                        items: ReasoningEffort.allCases.map { .init(id: $0, title: label($0)) })
                ], selected: model.reasoningEffort
            ) { effort in
                model.reasoningEffort = effort
                close()
            }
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
}
