#if os(iOS)
    import SwiftUI
    import UI

    extension View {
        /// Asks, once, whether what is said and asked may go to the AI companies the Mac uses.
        func asksAIConsent(_ consent: AIConsent?) -> some View {
            bottomSheet(
                PhoneCopy.aiCompanies,
                isPresented: Binding(get: { consent?.isAsking == true }, set: { consent?.isAsking = $0 }),
                onDismiss: { consent?.dismiss() }
            ) {
                if let consent { AIConsentView(names: consent.names, onAnswer: consent.answer) }
            }
        }
    }

    private struct AIConsentView: View {
        /// nil when the Mac can't say which they are.
        let names: [String]?
        let onAnswer: (Bool) -> Void

        var body: some View {
            VStack(spacing: Spacing.large) {
                Text(PhoneCopy.companiesUsed(names))
                    .font(Typography.title2)
                    .accessibilityAddTraits(.isHeader)
                Text(PhoneCopy.companiesNote)
                    .font(Typography.body)
                    .foregroundStyle(Palette.secondaryText)
                VStack(spacing: Spacing.medium) {
                    button(PhoneCopy.allow, isAllowed: true).buttonStyle(.glassProminent).tint(Palette.glowCore)
                    button(PhoneCopy.notNow, isAllowed: false).buttonStyle(.glass)
                }
                .controlSize(.extraLarge)
                if let url = AppLinks.privacy {
                    Link(AppLinks.privacyTitle, destination: url)
                        .font(Typography.callout)
                        .foregroundStyle(Palette.secondaryText)
                }
            }
            .multilineTextAlignment(.center)
            .padding(Spacing.xLarge)
        }

        private func button(_ title: String, isAllowed: Bool) -> some View {
            Button {
                onAnswer(isAllowed)
            } label: {
                Text(title).frame(maxWidth: .infinity)
            }
        }
    }

    #Preview("AI companies") {
        BottomSheet(PhoneCopy.aiCompanies) { AIConsentView(names: ["OpenAI", "Groq"]) { _ in } }
    }
#endif
