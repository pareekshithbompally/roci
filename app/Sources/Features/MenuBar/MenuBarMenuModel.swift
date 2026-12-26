#if os(macOS)
    import Client
    import Foundation
    import Observation

    /// The menu bar item's menu: read from Rust as it opens, and on a change only while open; nothing runs while closed.
    @Observable @MainActor
    public final class MenuBarMenuModel {
        public private(set) var menu = MenuBarModel()
        /// Now, ticking each second while the menu is open during a recording (Stop's clock).
        public private(set) var now = Date()
        private let client: any BackendClient
        private var isOpen = false
        private var ticking: Task<Void, Never>?

        public init(client: any BackendClient) {
            self.client = client
        }

        public func reload() async {
            if let menu = try? await client.getMenuBarModel() { self.menu = menu }
        }

        /// The menu opened: read it now, and tick Stop's clock while a recording runs.
        public func opened() {
            isOpen = true
            now = Date()
            Task { await reload() }
            ticking?.cancel()
            ticking = Task { [weak self] in
                while !Task.isCancelled {
                    try? await Task.sleep(for: .seconds(1))
                    guard let self, self.isRecording else { continue }
                    self.now = Date()
                }
            }
        }

        public func closed() {
            isOpen = false
            ticking?.cancel()
            ticking = nil
        }

        /// An event that can change the menu re-reads it while it is open.
        func receive(_ event: AppEvent) async {
            guard isOpen else { return }
            switch event {
            case .activityChanged, .recordingStarted, .recordingStopped, .recordingPauseChanged, .settingChanged,
                .mcpHostChanged, .dictationStateChanged, .meetingUpdated, .modelDownloadFinished, .lagged:
                await reload()
            default:
                break
            }
        }

        private var isRecording: Bool {
            menu.sections.contains { $0.contains { if case .stopRecording = $0.item { true } else { false } } }
        }
    }
#endif
