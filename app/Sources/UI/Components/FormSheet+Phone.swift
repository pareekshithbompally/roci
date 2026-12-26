#if os(iOS)
    import SwiftUI

    /// An iOS sheet: Cancel and the action in its bar, the fields in one scroll under them.
    extension FormSheet: View {
        public var body: some View {
            NavigationStack {
                ScrollView {
                    VStack(alignment: .leading, spacing: Spacing.large) {
                        content
                        if let failure { FailureNote(failure) }
                        if let leading {
                            Button(leading.title, role: leading.role, action: leading.action)
                                .disabled(isBusy || !leading.isEnabled)
                                .frame(minHeight: Control.touch)
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(Spacing.large)
                }
                .background(Palette.page)
                .toolbar {
                    ToolbarItem(placement: .principal) { Text(title).font(Typography.section) }
                    if showsCancel {
                        ToolbarItem(placement: .cancellationAction) {
                            Button(String(localized: "Cancel"), role: .cancel, action: cancel)
                        }
                    }
                    ToolbarItem(placement: .confirmationAction) {
                        if isBusy {
                            ProgressView().accessibilityLabel(busyAction ?? action)
                        } else {
                            Button(action, action: onSubmit).disabled(!canSubmit)
                        }
                    }
                }
                .toolbarTitleDisplayMode(.inline)
            }
            .tint(Palette.accent)
            .interactiveDismissDisabled(isDirty)
            .confirmationDialog(
                String(localized: "Discard changes?"), isPresented: $confirmingDiscard, titleVisibility: .visible
            ) {
                Button(String(localized: "Discard"), role: .destructive, action: onCancel)
                Button(String(localized: "Keep Editing"), role: .cancel) {}
            }
        }
    }
#endif
