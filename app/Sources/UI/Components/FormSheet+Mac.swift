#if os(macOS)
    import SwiftUI

    extension FormSheet: View {
        public var body: some View {
            VStack(alignment: .leading, spacing: Spacing.large) {
                Text(title).font(Typography.title2).foregroundStyle(Palette.primaryText)
                content
                if let failure { FailureNote(failure) }
                HStack(spacing: Spacing.small) {
                    if let leading {
                        Button(leading.title, role: leading.role, action: leading.action)
                            .disabled(isBusy || !leading.isEnabled)
                    }
                    Spacer()
                    if isBusy { ProgressView().controlSize(.small) }
                    if showsCancel {
                        Button(String(localized: "Cancel"), role: .cancel, action: cancel)
                            .keyboardShortcut(.cancelAction)
                    }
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
            .onEscape(perform: cancel)
            .confirmationDialog(
                String(localized: "Discard changes?"), isPresented: $confirmingDiscard, titleVisibility: .visible
            ) {
                Button(String(localized: "Discard"), role: .destructive, action: onCancel)
                Button(String(localized: "Keep Editing"), role: .cancel) {}
            }
        }
    }
#endif
