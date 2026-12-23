import SwiftUI

/// A setting picked from a few values, as a pop-up menu that saves each choice; a value that is none of them reads Custom.
public struct SettingsMenuRow<Value: Hashable>: View {
    private let title: String
    private let value: Value?
    private let options: [Value]
    private let label: (Value) -> String
    private let save: @MainActor (Value) async -> Void

    public init(
        _ title: String, _ value: Value?, _ options: [Value], label: @escaping (Value) -> String,
        save: @escaping @MainActor (Value) async -> Void
    ) {
        self.title = title
        self.value = value
        self.options = options
        self.label = label
        self.save = save
    }

    public var body: some View {
        SettingsRow(title) {
            Picker(title, selection: choice) {
                if value.map(options.contains) != true { Text("Custom").tag(Value?.none) }
                ForEach(options, id: \.self) { Text(label($0)).tag(Value?.some($0)) }
            }
            .settingsMenu()
        }
    }

    private var choice: Binding<Value?> {
        Binding(get: { value }, set: { new in if let new { Task { await save(new) } } })
    }
}

#Preview("Settings menu row", traits: .sizeThatFitsLayout) {
    SettingsSection("Limits") {
        SettingsMenuRow("Max time per run", 10, [5, 10, 20], label: { "\($0) minutes" }) { _ in }
        SettingsMenuRow("Max tool calls", 7, [10, 20], label: { "\($0)" }) { _ in }
    }
    .padding()
}
