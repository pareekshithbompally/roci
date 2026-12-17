import SwiftUI

/// A sheet that adds or edits one thing (Add Server, Add Model, Rename): its title, its fields, the failure of the last
/// submit, then Delete at the start, Cancel (Esc) and the action (Return) at the end, as macOS sheets put them. Cancelling with changes asks to discard
/// them first; the action shows its busy title while it runs (docs/design-system.md §5).
public struct FormSheet<Content: View>: View {
    private let title: String
    private let action: String
    private let busyAction: String?
    private let isBusy: Bool
    private let canSubmit: Bool
    private let isDirty: Bool
    private let failure: String?
    private let delete: Delete?
    private let onCancel: () -> Void
    private let onSubmit: () -> Void
    private let content: Content
    @State private var confirmingDiscard = false

    /// Deleting what the sheet edits, at the start of its buttons.
    public struct Delete {
        let title: String
        let action: () -> Void

        public init(_ title: String, action: @escaping () -> Void) {
            self.title = title
            self.action = action
        }
    }

    public init(
        _ title: String, action: String, busyAction: String? = nil, isBusy: Bool = false, canSubmit: Bool = true,
        isDirty: Bool = false, failure: String? = nil, delete: Delete? = nil, onCancel: @escaping () -> Void,
        onSubmit: @escaping () -> Void, @ViewBuilder content: () -> Content
    ) {
        self.title = title
        self.action = action
        self.busyAction = busyAction
        self.isBusy = isBusy
        self.canSubmit = canSubmit
        self.isDirty = isDirty
        self.failure = failure
        self.delete = delete
        self.onCancel = onCancel
        self.onSubmit = onSubmit
        self.content = content()
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.large) {
            Text(title).font(Typography.title2).foregroundStyle(Palette.primaryText)
            content
            if let failure { FailureNote(failure) }
            HStack(spacing: Spacing.small) {
                if let delete {
                    Button(delete.title, role: .destructive, action: delete.action).disabled(isBusy)
                }
                Spacer()
                if isBusy { ProgressView().controlSize(.small) }
                Button(String(localized: "Cancel"), role: .cancel, action: cancel)
                    .keyboardShortcut(.cancelAction)
                Button(isBusy ? busyAction ?? action : action, action: onSubmit)
                    .keyboardShortcut(.defaultAction)
                    .disabled(!canSubmit || isBusy)
            }
        }
        .padding(Spacing.large)
        .frame(width: Layout.sheetWidth)
        .background(Palette.page)
        // A sheet is its own window: it takes the app's accent itself.
        .tint(Palette.accent)
        .interactiveDismissDisabled(isDirty)
        .confirmationDialog(
            String(localized: "Discard changes?"), isPresented: $confirmingDiscard, titleVisibility: .visible
        ) {
            Button(String(localized: "Discard"), role: .destructive, action: onCancel)
            Button(String(localized: "Keep Editing"), role: .cancel) {}
        }
    }

    private func cancel() {
        if isDirty { confirmingDiscard = true } else { onCancel() }
    }
}

/// A choice of two to four short, exclusive options in a settings row, as a segmented control (HIG): Theme, a model's
/// set. Longer or more options take a menu (`settingsMenu`).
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
