import SwiftUI

/// A form in the side pane: the system's grouped form fading under the pane's title, its one button at the bottom.
public struct PaneForm<Content: View>: View {
    private let action: String
    private let canSubmit: Bool
    private let failure: String?
    private let onSubmit: () -> Void
    private let content: Content

    public init(
        action: String, canSubmit: Bool, failure: String? = nil, onSubmit: @escaping () -> Void,
        @ViewBuilder content: () -> Content
    ) {
        self.action = action
        self.canSubmit = canSubmit
        self.failure = failure
        self.onSubmit = onSubmit
        self.content = content()
    }

    public var body: some View {
        VStack(spacing: .zero) {
            Form { content }
                .formStyle(.grouped)
                .scrollContentBackground(.hidden)
                .scrollEdgeFade()
            HStack {
                if let failure { FailureNote(failure) }
                Spacer()
                Button(action, action: onSubmit)
                    .buttonStyle(.borderedProminent)
                    .keyboardShortcut(.defaultAction)
                    .disabled(!canSubmit)
            }
            .padding(Spacing.large)
        }
    }
}

#Preview("Pane form", traits: .fixedLayout(width: Layout.paneWidth, height: Layout.previewPaneHeight)) {
    PaneForm(action: "Add", canSubmit: true, failure: "Couldn’t save.", onSubmit: {}) {
        ForEach(0..<4) { section in
            Section("Section \(section)") {
                Toggle("One", isOn: .constant(true))
                Toggle("Two", isOn: .constant(false))
            }
        }
    }
}
