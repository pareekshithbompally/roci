import SwiftUI

/// A native menu that chooses one value. Each option is a native menu item with the system's highlight, check,
/// keyboard and VoiceOver, its `MenuOption` showing a grey detail line under its title (Apple draws subtitles for
/// toggles and buttons in menus, not for picker rows). Options may sit in `Section`s, shown under their titles with
/// separators between (docs/design-system.md §5). The caller styles the button that opens it (`.buttonStyle(.chip)`).
///
/// `title` names the setting and `value` the chosen option for VoiceOver ("Chat, GPT-4.1"): the label only shows the value.
///
///     SelectionMenu(String(localized: "Chat"), value: model, selection: $model) { option in
///         Section("OpenAI") {
///             option("gpt-4.1") { MenuOption("GPT-4.1") }
///         }
///     } label: { Text(model) }
public struct SelectionMenu<Value: Hashable & Sendable, Options: View, Label: View>: View {
    private let title: String
    private let value: String
    private let options: Options
    private let label: Label

    public init(
        _ title: String, value: String, selection: Binding<Value>,
        @ViewBuilder options: (MenuChoice<Value>) -> Options, @ViewBuilder label: () -> Label
    ) {
        self.title = title
        self.value = value
        self.options = options(MenuChoice(selection: selection))
        self.label = label()
    }

    public var body: some View {
        Menu {
            options
        } label: {
            label
        }
        .menuStyle(.button)
        .accessibilityLabel(title)
        .accessibilityValue(value)
    }

}

/// Makes a `SelectionMenu`'s options: `option(value) { MenuOption(…) }` is one menu item, checked while `value` is
/// chosen, that chooses it.
@MainActor
public struct MenuChoice<Value: Hashable & Sendable> {
    let selection: Binding<Value>

    public init(selection: Binding<Value>) {
        self.selection = selection
    }

    public func callAsFunction(_ value: Value, @ViewBuilder content: () -> MenuOption) -> some View {
        Toggle(
            isOn: Binding(
                get: { selection.wrappedValue == value },
                set: { isOn in if isOn { selection.wrappedValue = value } })
        ) {
            content()
        }
    }
}

#Preview("Selection menu") {
    @Previewable @State var choice = "b"
    SelectionMenu("Choice", value: choice, selection: $choice) { option in
        Section("Group") {
            option("a") { MenuOption("Option A", detail: "Its detail line", image: Image(systemName: "a.circle")) }
            option("b") { MenuOption("Option B", detail: "Its detail line", image: Image(systemName: "b.circle")) }
        }
    } label: {
        Text(choice)
    }
    .buttonStyle(.chip)
    .fixedSize()
    .padding(Spacing.large)
    .background(Palette.page)
}
