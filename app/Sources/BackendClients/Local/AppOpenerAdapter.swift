#if os(macOS)
    import Bindings
    import Client

    /// `AppOpener` as the backend's `AppLauncher` callback (ADR 0020).
    final class AppOpenerAdapter: AppLauncher {
        private let opener: any AppOpener

        init(_ opener: any AppOpener) {
            self.opener = opener
        }

        func launchApp() throws {
            if CallbackThread.assertOffMain() != nil {
                throw PlatformError.Failed(message: "called on the main thread")
            }
            try PlatformError.bridging { try opener.openApp() }
        }
    }
#endif
