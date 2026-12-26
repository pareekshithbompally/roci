#if os(macOS)
    import Bindings
    import Client
    import Foundation

    extension UrlActionLink {
        /// The app's links for other apps, in the order Settings lists them, built with the app's `scheme`.
        public static func list(scheme: String) -> [UrlActionLink] {
            Bindings.listUrlActionLinks(scheme: scheme).map(UrlActionLink.init)
        }

        init(_ value: Bindings.UrlActionLink) {
            let kind: UrlActionKind =
                switch value.kind {
                case .record: .record
                case .stop: .stop
                case .ask: .ask
                case .meeting: .meeting
                case .show: .show
                case .settings: .settings
                }
            self.init(kind: kind, link: value.link)
        }
    }
#endif
