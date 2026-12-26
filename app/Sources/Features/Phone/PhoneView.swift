#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// The paired iPhone app: chats at the root, a chat or Dictations over them.
    public struct PhoneView: View {
        @Bindable private var model: PhoneViewModel
        private let onUnpair: () -> Void

        public init(model: PhoneViewModel, onUnpair: @escaping () -> Void) {
            self.model = model
            self.onUnpair = onUnpair
        }

        public var body: some View {
            NavigationStack(path: $model.path) {
                ChatListView(model: model)
                    .navigationDestination(for: PhoneViewModel.Screen.self, destination: screen)
            }
            .environment(\.openDestination) { model.open($0) }
            .task { await model.follow() }
            .alert(
                model.notice ?? "",
                isPresented: Binding(get: { model.notice != nil }, set: { if !$0 { model.notice = nil } })
            ) {}
            // Copper is for Send and what is on; the rest is the text's own black or white.
            .tint(Palette.primaryText)
        }

        private func screen(_ screen: PhoneViewModel.Screen) -> some View {
            Group {
                switch screen {
                case .newChat, .chat:
                    let chat = model.chat(for: screen)
                    Page(title: chat.title.isEmpty ? SharedCopy.newChat : chat.title) {
                        ChatView(model: chat, appName: model.appName, isPage: true) { _ in model.pointToComputer() }
                    }
                case .dictations:
                    PhoneDictationsView(model: model.dictations)
                case .settings: PhoneAppSettingsView(model: model, onUnpair: onUnpair)
                case .artifact(let path):
                    Page(title: model.artifact.selected?.title ?? "") { ArtifactPane(model: model.artifact) }
                        .task { await model.artifact.open(path: path) }
                }
            }
            .navigationBarTitleDisplayMode(.inline)
            .connectionNote(model.problem)
        }
    }

    extension View {
        /// A quiet line under the title while the Mac can't be used; what was read stays readable.
        func connectionNote(_ problem: String?) -> some View {
            safeAreaInset(edge: .top, spacing: .zero) {
                if let problem {
                    Text(problem)
                        .font(Typography.callout)
                        .foregroundStyle(Palette.secondaryText)
                        .multilineTextAlignment(.center)
                        .padding(.vertical, Spacing.xSmall)
                        .padding(.horizontal, Spacing.medium)
                        .frame(maxWidth: .infinity)
                        .transition(.opacity)
                }
            }
            .motion(Motion.standard, value: problem)
        }
    }
#endif
