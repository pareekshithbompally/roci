#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// The paired iPhone app: chats at the root, a chat or Dictations over them.
    public struct PhoneView: View {
        @Bindable private var model: PhoneViewModel

        public init(model: PhoneViewModel) {
            self.model = model
        }

        public var body: some View {
            NavigationStack(path: $model.path) {
                ChatListView(model: model)
                    .navigationDestination(for: PhoneViewModel.Screen.self, destination: screen)
            }
            .environment(\.openDestination) { model.open($0) }
            .task { await model.follow() }
            .asksAboutChats(model)
            .alert(
                model.notice ?? "",
                isPresented: Binding(get: { model.notice != nil }, set: { if !$0 { model.notice = nil } })
            ) {}
            .bottomSheet(PhoneCopy.awayTitle(appName: model.appName), isPresented: $model.showsAwaySetup) {
                AwaySetupView(appName: model.appName)
            }
            // Copper is for the main button and what is on; the rest is the text's own black or white.
            .tint(Palette.primaryText)
        }

        private func screen(_ screen: PhoneViewModel.Screen) -> some View {
            Group {
                switch screen {
                case .newChat, .chat:
                    chatPage(model.chat(for: screen))
                case .search:
                    ChatSearchView(model: model.search).connectionNotice(model)
                case .dictations:
                    PhoneDictationsView(
                        model: model.dictations, speech: model.speech, changeOnComputer: model.changeOnComputer
                    )
                    .connectionNotice(model)
                case .settings: PhoneAppSettingsView(model: model)
                case .dictationSettings: PhoneSpeechSettingsView(model: model.speech, appName: model.appName)
                case .artifact(let path): PhoneArtifactPage(model: model, path: path)
                }
            }
            // A list has its large title; the rest give the room to what they hold.
            .navigationBarTitleDisplayMode(screen == .dictations ? .large : .inline)
        }

        /// A chat; one that isn't saved here says so while the Mac is away, and opens once it is back.
        private func chatPage(_ chat: ChatViewModel) -> some View {
            Page(title: chat.title.isEmpty ? SharedCopy.newChat : chat.title) {
                if chat.isOutOfReach {
                    OpensLater(title: PhoneCopy.noChatHere)
                        .task(id: model.connection) { await model.reopen(chat) }
                } else {
                    ChatView(
                        model: chat, appName: model.appName, isPage: true,
                        actions: model.item(ofChat: chat.sessionId).map(model.actions(for:))
                    ) { _ in model.pointToComputer() }
                }
            }
            .connectionNotice(model, isHidden: chat.isOutOfReach)
            .task(id: chat.sessionId) { await model.findRow(ofChat: chat.sessionId) }
        }
    }

    /// An artifact alone; one the Mac was away for opens once it is back.
    private struct PhoneArtifactPage: View {
        let model: PhoneViewModel
        let path: String
        @State private var isOpen = false

        private var opensLater: Bool { !isOpen && model.problem?.passes == true }

        var body: some View {
            Page(title: model.artifact.selected?.title ?? "") {
                if opensLater {
                    OpensLater(title: PhoneCopy.noArtifactHere)
                } else {
                    ArtifactPane(model: model.artifact)
                }
            }
            .task(id: model.connection) {
                guard !isOpen else { return }
                await model.artifact.open(path: path)
                isOpen = model.artifact.page != nil
            }
            .connectionNotice(model, isHidden: opensLater)
        }
    }

    /// A page whose content is on the Mac alone, while the Mac is away.
    private struct OpensLater: View {
        let title: String

        var body: some View {
            EmptyState(title, glyph: .connection(isConnected: false), message: PhoneCopy.opensLater)
        }
    }
#endif
