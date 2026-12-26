#if os(macOS)
    import Bindings
    import Client
    import Foundation

    extension UrlAction {
        /// The action `url` asks for when it is one of the app's links (`scheme`, from its bundle); nil for any other URL.
        public static func parse(_ url: URL, scheme: String) -> UrlAction? {
            Bindings.parseUrlAction(url: url.absoluteString, scheme: scheme).map(UrlAction.init)
        }

        init(_ value: Bindings.UrlAction) {
            switch value {
            case .record: self = .record
            case .stop: self = .stop
            case .show: self = .show
            case .settings: self = .settings
            case .ask(let question): self = .ask(question: question)
            case .meeting(let id): self = .meeting(id: id)
            }
        }
    }
#endif
