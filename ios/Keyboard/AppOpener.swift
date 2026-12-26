import UIKit

/// Opens the app from its keyboard. iOS has no call for it: the keyboard's own `UIApplication` is asked by name.
@MainActor
enum AppOpener {
    private typealias Open = @convention(c) (AnyObject, Selector, NSURL, NSDictionary, AnyObject?) -> Void

    /// False when iOS offers no way: the keyboard then says to open the app by hand.
    static func open(_ url: URL, from responder: UIResponder) -> Bool {
        let selector = NSSelectorFromString("openURL:options:completionHandler:")
        let chain = sequence(first: responder, next: \.next)
        guard let application = chain.first(where: { $0 is UIApplication }), application.responds(to: selector) else {
            return false
        }
        unsafeBitCast(application.method(for: selector), to: Open.self)(
            application, selector, url as NSURL, NSDictionary(), nil)
        return true
    }
}
