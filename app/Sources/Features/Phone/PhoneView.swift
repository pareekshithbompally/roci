#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// The paired iPhone app: chats at the root, a chat or Dictations over them.
    public struct PhoneView<Scanner: View>: View {
        @Bindable private var model: PhoneViewModel
        private let scanner: (@escaping (String) -> Void, Binding<Bool>) -> Scanner

        /// `scanner`: the camera that reads a Mac's code, as `PairingView` takes it.
        public init(
            model: PhoneViewModel,
            @ViewBuilder scanner: @escaping (@escaping (String) -> Void, Binding<Bool>) -> Scanner
        ) {
            self.model = model
            self.scanner = scanner
        }

        public var body: some View {
            NavigationStack(path: $model.path) {
                ChatListView(model: model)
                    .navigationDestination(for: PhoneViewModel.Screen.self, destination: screen)
            }
            .environment(\.openDestination) { model.open($0) }
            .environment(\.bringFile, model.bringFile)
            .task { await model.follow() }
            .asksAboutChats(model)
            .asksAIConsent(model.consent, appName: model.appName)
            .asksBeforeLeaving(model)
            .asksAboutVoice(model.voice) { _ in model.pointToComputer() }
            .alert(
                model.notice ?? "",
                isPresented: Binding(get: { model.notice != nil }, set: { if !$0 { model.notice = nil } })
            ) {}
            .bottomSheet(AwayCopy.title, isPresented: $model.showsAwaySetup) {
                AwaySetupView(model: model.away, appName: model.appName, computer: model.computer.name)
            }
            .bottomSheet(PhoneCopy.scan, isPresented: $model.showsPairing) {
                if let computers = model.computers {
                    PairingSheet(appName: model.appName, computers: computers, scanner: scanner)
                }
            }
            // Copper is for the voice and what is on; the rest is the text's own black or white.
            .tint(Palette.primaryText)
        }

        private func screen(_ screen: PhoneViewModel.Screen) -> some View {
            Group {
                switch screen {
                case .newChat, .chat:
                    chatPage(model.chat(for: screen))
                case .search:
                    ChatSearchView(model: model.search, isAway: model.problem != nil).connectionNotice(model)
                case .dictations:
                    PhoneDictationsView(
                        model: model.dictations, speech: model.speech, isAway: model.problem != nil,
                        changeOnComputer: model.changeOnComputer
                    )
                    .connectionNotice(model)
                case .gallery:
                    PhoneGalleryView(model: model.gallery, changeOnComputer: model.changeOnComputer)
                        .connectionNotice(model)
                case .image(let path):
                    Page(title: GalleryCopy.kind(.image)) {
                        ImagePage(model: model.gallery, path: path, changeOnComputer: model.changeOnComputer) {
                            model.path.removeAll { $0 == screen }
                        }
                    }
                    .connectionNotice(model)
                case .settings: PhoneAppSettingsView(model: model)
                case .dictationSettings: PhoneSpeechSettingsView(phone: model)
                case .artifact(let path): PhoneArtifactPage(model: model, path: path)
                }
            }
            // One title that never moves, so what stands under it (`connectionNotice`) doesn't either.
            .navigationBarTitleDisplayMode(.inline)
        }

        /// A chat; one that isn't saved here says so while the Mac is away, and opens once it is back.
        private func chatPage(_ chat: ChatViewModel) -> some View {
            Page(title: chat.title.isEmpty ? SharedCopy.newChat : chat.title) {
                if chat.isOutOfReach {
                    NeedsComputer(title: PhoneCopy.noChatHere)
                        .task(id: model.connection) { await model.reopen(chat) }
                } else {
                    ChatView(
                        model: chat, appName: model.appName, voice: model.voice, isPage: true,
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
                    NeedsComputer(title: PhoneCopy.noArtifactHere)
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

#endif
