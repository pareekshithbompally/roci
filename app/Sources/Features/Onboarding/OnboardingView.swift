#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// The first-run setup sheet: a step at a time; Set Up Later (Esc), Back and Continue (Return) as macOS sheets place them.
    public struct OnboardingView: View {
        @Bindable var model: OnboardingViewModel
        private let appName: String

        public init(model: OnboardingViewModel, appName: String) {
            self.model = model
            self.appName = appName
        }

        public var body: some View {
            VStack(alignment: .leading, spacing: Spacing.large) {
                // The welcome stands in the middle; a step with a list starts at the top. The buttons never move.
                step.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: model.isFirst ? .center : .topLeading)
                HStack(spacing: Spacing.small) {
                    Button(OnboardingCopy.later) { Task { await model.finish() } }
                        .keyboardShortcut(.cancelAction)
                    Spacer()
                    if !model.isFirst { Button(OnboardingCopy.back) { model.back() } }
                    if model.step == .models {
                        Button(OnboardingCopy.setUpModels) { Task { await model.finish(opening: .providers) } }
                            .keyboardShortcut(.defaultAction)
                    } else {
                        Button(OnboardingCopy.continue) { Task { await model.next() } }
                            .keyboardShortcut(.defaultAction)
                    }
                }
            }
            .padding(Spacing.xLarge)
            .frame(width: Layout.onboardingWidth, height: Layout.onboardingHeight)
            .background(Palette.page)
            // A sheet is its own window: it takes the app's accent itself.
            .tint(Palette.accent)
            .interactiveDismissDisabled()
        }

        @ViewBuilder private var step: some View {
            switch model.step {
            case .welcome:
                PaneHeader(
                    art: Art.pane("welcome-talk"), title: OnboardingCopy.welcomeTitle(appName),
                    description: OnboardingCopy.welcome)
            case .permissions:
                VStack(alignment: .leading, spacing: Spacing.medium) {
                    Text(OnboardingCopy.permissionsTitle).font(Typography.title2)
                    SettingsSection(OnboardingCopy.required) {
                        permissionRow(OnboardingCopy.microphone, OnboardingCopy.microphoneDetail, model.microphone) {
                            await model.ask(.microphone)
                        } settings: {
                            model.openSettings(.microphone)
                        }
                        permissionRow(OnboardingCopy.systemAudio, OnboardingCopy.systemAudioDetail, model.systemAudio) {
                            await model.ask(.systemAudio)
                        } settings: {
                            model.openSettings(.systemAudio)
                        }
                    }
                    SettingsSection(OnboardingCopy.optional) {
                        permissionRow(OnboardingCopy.calendar, OnboardingCopy.calendarDetail, model.calendar) {
                            await model.ask(.calendars)
                        } settings: {
                            model.openSettings(.calendars)
                        }
                        permissionRow(
                            OnboardingCopy.notifications, OnboardingCopy.notificationsDetail, model.notifications
                        ) {
                            await model.askNotifications()
                        } settings: {
                            model.openSettings(.notifications)
                        }
                    }
                }
            case .models:
                VStack(alignment: .leading, spacing: Spacing.medium) {
                    Text(OnboardingCopy.modelsTitle).font(Typography.title2)
                    Text(OnboardingCopy.models).font(Typography.body).foregroundStyle(Palette.secondaryText)
                    SettingsSection {
                        ForEach(OnboardingCopy.sources, id: \.title) { source in
                            SettingsRow(source.title, detail: source.detail, glyph: .symbol(source.symbol)) {
                                EmptyView()
                            }
                        }
                    }
                }
            }
        }

        private func permissionRow(
            _ title: String, _ detail: String, _ state: PermissionAction.State, ask: @escaping () async -> Void,
            settings: @escaping () -> Void
        ) -> some View {
            SettingsRow(title, detail: detail) {
                PermissionAction(state, onAsk: { Task { await ask() } }, onOpenSettings: settings)
            }
        }
    }
#endif
