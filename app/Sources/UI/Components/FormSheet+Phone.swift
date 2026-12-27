#if os(iOS)
    import SwiftUI

    /// An iPhone form in the bottom sheet: its fields' sections, its other action last, ✕ and ✓ in the bar.
    extension FormSheet: View {
        public var body: some View {
            BottomSheet(title, showsClose: false) {
                Form {
                    content
                    if let failure { FailureNote(failure) }
                    if let leading {
                        Button(leading.title, role: leading.role, action: leading.action)
                            .disabled(isBusy || !leading.isEnabled)
                    }
                }
                .groupedCards()
                .toolbar {
                    if showsCancel {
                        ToolbarItem(placement: .cancellationAction) { Button(role: .close, action: cancel) }
                    }
                    ToolbarItem(placement: .confirmationAction) {
                        if isBusy {
                            ProgressView().accessibilityLabel(busyAction ?? action)
                        } else {
                            Button(role: .confirm, action: onSubmit)
                                .tint(Palette.glowCore)
                                .disabled(!canSubmit)
                                .accessibilityLabel(action)
                        }
                    }
                }
            }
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
