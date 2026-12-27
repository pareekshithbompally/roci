#if os(iOS)
    import SwiftUI
    import UI

    extension View {
        /// Asks, once, whether what is said and asked may go to the AI companies the Mac uses.
        func asksAIConsent(_ consent: AIConsent?, appName: String) -> some View {
            bottomSheet(
                PhoneCopy.aiCompanies,
                isPresented: Binding(get: { consent?.isAsking == true }, set: { consent?.isAsking = $0 })
            ) {
                if let consent { AIConsentView(appName: appName, names: consent.names, onAnswer: consent.answer) }
            }
        }
    }

    private struct AIConsentView: View {
        let appName: String
        /// nil when the Mac can't say which they are.
        let names: [String]?
        let onAnswer: (Bool) -> Void

        var body: some View {
            ScrollView {
                VStack(spacing: Spacing.large) {
                    Text(PhoneCopy.companiesUsed(names))
                        .font(Typography.title2)
                        .accessibilityAddTraits(.isHeader)
                    Text(PhoneCopy.companiesNote(appName: appName))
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
            .scrollBounceBehavior(.basedOnSize)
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
        BottomSheet(PhoneCopy.aiCompanies) { AIConsentView(appName: "App", names: ["OpenAI", "Groq"]) { _ in } }
    }
#endif
