import SwiftUI

/// A form sheet's other button, at the start of its row: Delete…, Duplicate, Reset to Default.
public struct FormSheetButton {
    let title: String
    let role: ButtonRole?
    let isEnabled: Bool
    let action: () -> Void

    public init(_ title: String, role: ButtonRole? = nil, isEnabled: Bool = true, action: @escaping () -> Void) {
        self.title = title
        self.role = role
        self.isEnabled = isEnabled
        self.action = action
    }
}

/// A sheet that adds or edits one thing: its title, its fields, the failure of the last submit.
public struct FormSheet<Content: View> {
    let title: String
    let action: String
    let busyAction: String?
    let isBusy: Bool
    let canSubmit: Bool
    let isDirty: Bool
    let failure: String?
    let showsCancel: Bool
    let leading: FormSheetButton?
    let onCancel: () -> Void
    let onSubmit: () -> Void
    let content: Content
    @State var confirmingDiscard = false

    /// `showsCancel`: false for a sheet that only shows something; Esc still closes it.
    public init(
        _ title: String, action: String, busyAction: String? = nil, isBusy: Bool = false, canSubmit: Bool = true,
        isDirty: Bool = false, failure: String? = nil, showsCancel: Bool = true, leading: FormSheetButton? = nil,
        onCancel: @escaping () -> Void, onSubmit: @escaping () -> Void, @ViewBuilder content: () -> Content
    ) {
        self.title = title
        self.action = action
        self.busyAction = busyAction
        self.isBusy = isBusy
        self.canSubmit = canSubmit
        self.isDirty = isDirty
        self.failure = failure
        self.showsCancel = showsCancel
        self.leading = leading
        self.onCancel = onCancel
        self.onSubmit = onSubmit
        self.content = content()
    }

    func cancel() {
        if isDirty { confirmingDiscard = true } else { onCancel() }
    }
}

/// A choice of two to four short, exclusive options in a settings row, as a segmented control: Theme, a model's set.
public struct SegmentedChoice<Value: Hashable>: View {
    private let title: String
    private let options: [(value: Value, label: String)]
    @Binding private var selection: Value

    public init(_ title: String, selection: Binding<Value>, options: [(value: Value, label: String)]) {
        self.title = title
        self.options = options
        _selection = selection
    }

    public var body: some View {
        Picker(title, selection: $selection) {
            ForEach(options, id: \.value) { Text($0.label).tag($0.value) }
        }
        .pickerStyle(.segmented)
        .labelsHidden()
        .fixedSize()
    }
}

#Preview("Form sheet", traits: .fixedLayout(width: Layout.sheetWidth, height: Layout.previewShort)) {
    FormSheet("Add Server", action: "Add Server", onCancel: {}, onSubmit: {}) {
        TextField("Address", text: .constant("http://localhost:"))
    }
}

#Preview("Form sheet: busy, failed", traits: .fixedLayout(width: Layout.sheetWidth, height: Layout.previewShort)) {
    FormSheet(
        "Add Server", action: "Add Server", busyAction: "Connecting…", isBusy: true,
        failure: "No OpenAI-compatible server answered at http://localhost:9000/v1.", onCancel: {}, onSubmit: {}
    ) {
        TextField("Address", text: .constant("localhost:9000"))
    }
}

#Preview("Segmented choice") {
    SegmentedChoice(
        "Theme", selection: .constant("system"),
        options: [("system", "System"), ("light", "Light"), ("dark", "Dark")]
    )
    .padding(Spacing.large)
    .background(Palette.page)
}
