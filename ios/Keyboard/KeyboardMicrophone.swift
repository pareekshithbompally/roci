import UIKit
import WebKit

/// The microphone, as a keyboard can have it: iOS gives an extension none, but gives one to a web page inside it (docs/adr/0047).
@MainActor
final class KeyboardMicrophone: NSObject {
    /// A slice of what it hears: 16 kHz mono, and how loud each voice band is, dBFS.
    struct Sound {
        let samples: [Float]
        let bands: [Float]
    }

    enum Failure: Error { case notAllowed, unavailable }

    /// One for the whole process: iOS keeps the process between keyboards, and each web view costs memory.
    static let shared = KeyboardMicrophone()

    private static let channel = "microphone"
    /// A page has the microphone only from a secure origin; nothing is ever loaded from this one.
    private static let origin = URL(string: "https://keyboard.invalid/")
    /// How long opening may take, and closing.
    private static let openLimit = Duration.seconds(4)
    private static let closeLimit = Duration.milliseconds(500)

    private var page: WKWebView?
    private var isLoaded = false
    private weak var host: UIView?
    private var listening: AsyncThrowingStream<Sound, any Error>.Continuation?
    /// Which `listen` a message of the page belongs to.
    private var turn = 0
    /// Gives up on a page that doesn't answer.
    private var deadline: Task<Void, Never>?

    /// `close` was asked for: the last slices still come.
    private var isClosing = false

    /// The page is here already, so dictating takes little more memory.
    var isReady: Bool { page != nil }

    /// Listens from `host`; its page loads when it is asked for.
    func attach(to host: UIView) { self.host = host }

    /// Loads its page, so that dictating only has the microphone to open. It asks for nothing yet.
    func load() {
        guard let host else { return }
        let page = page ?? makePage()
        if page.superview !== host { host.addSubview(page) }
    }

    /// `host` is going: a page left in it would keep the whole keyboard in memory.
    func detach(from host: UIView) {
        guard self.host === host else { return }
        page?.removeFromSuperview()
        self.host = nil
    }

    /// Memory is short: the page goes, unless it listens.
    func release() {
        if listening == nil { discardPage(nil) }
    }

    /// Opens the microphone. Ends once `close` is done, or another app took the microphone; throws when it can't open.
    func listen() -> AsyncThrowingStream<Sound, any Error> {
        end(nil)
        turn += 1
        isClosing = false
        let (sounds, continuation) = AsyncThrowingStream.makeStream(of: Sound.self)
        listening = continuation
        load()
        if isLoaded { run("openMicrophone") }
        wait(Self.openLimit) { $0.discardPage(Failure.unavailable) }
        return sounds
    }

    func close() {
        guard listening != nil, !isClosing else { return }
        isClosing = true
        run("closeMicrophone")
        wait(Self.closeLimit) { $0.discardPage(nil) }
    }

    // MARK: The page

    private func makePage() -> WKWebView {
        let setup = WKWebViewConfiguration()
        setup.websiteDataStore = .nonPersistent()
        setup.allowsInlineMediaPlayback = true
        setup.mediaTypesRequiringUserActionForPlayback = []
        setup.userContentController.add(MessageRelay(self), name: Self.channel)
        // It must be in the window to run, and is never seen or touched.
        let page = WKWebView(frame: CGRect(x: 0, y: 0, width: 1, height: 1), configuration: setup)
        page.alpha = 0.02
        page.isUserInteractionEnabled = false
        page.accessibilityElementsHidden = true
        page.navigationDelegate = self
        page.uiDelegate = self
        let source = Bundle.main.url(forResource: "Microphone", withExtension: "html")
        page.loadHTMLString(source.flatMap { try? String(contentsOf: $0, encoding: .utf8) } ?? "", baseURL: Self.origin)
        self.page = page
        return page
    }

    private func run(_ function: String) { page?.evaluateJavaScript("void \(function)(\(turn))") }

    /// The page is of no more use; ending its process lets the microphone go whatever state it was in.
    private func discardPage(_ failure: Failure?) {
        page?.configuration.userContentController.removeScriptMessageHandler(forName: Self.channel)
        page?.loadHTMLString("", baseURL: nil)
        page?.removeFromSuperview()
        page = nil
        isLoaded = false
        end(failure)
    }

    private func end(_ failure: Failure?) {
        deadline?.cancel()
        listening?.finish(throwing: failure)
        listening = nil
    }

    private func wait(_ limit: Duration, then act: @escaping @MainActor (KeyboardMicrophone) -> Void) {
        deadline?.cancel()
        deadline = Task { [weak self] in
            try? await Task.sleep(for: limit)
            guard !Task.isCancelled, let self else { return }
            act(self)
        }
    }

    fileprivate func take(_ message: [String: Any]) {
        guard message["id"] as? Int == turn, listening != nil else { return }
        switch message["kind"] as? String {
        case "sound": hear(message)
        case "refused": end(message["reason"] as? String == "NotAllowedError" ? .notAllowed : .unavailable)
        case "lost": close()
        case "closed": end(nil)
        default: break
        }
    }

    private func hear(_ message: [String: Any]) {
        guard let encoded = message["samples"] as? String, let pcm = Data(base64Encoded: encoded) else { return }
        if !isClosing { deadline?.cancel() }
        let samples = pcm.withUnsafeBytes { $0.bindMemory(to: Int16.self).map { Float($0) / Float(Int16.max) } }
        let bands = (message["bands"] as? [NSNumber])?.map(\.floatValue) ?? []
        listening?.yield(Sound(samples: samples, bands: bands))
    }
}

extension KeyboardMicrophone: WKNavigationDelegate, WKUIDelegate {
    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        guard webView === page else { return }
        isLoaded = true
        if listening != nil, !isClosing { run("openMicrophone") }
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        if webView === page { discardPage(nil) }
    }

    func webView(
        _ webView: WKWebView, requestMediaCapturePermissionFor origin: WKSecurityOrigin,
        initiatedByFrame frame: WKFrameInfo, type: WKMediaCaptureType,
        decisionHandler: @escaping @MainActor (WKPermissionDecision) -> Void
    ) {
        decisionHandler(type == .microphone ? .grant : .deny)
    }
}

/// WebKit holds its message handlers for good; this one holds the microphone weakly.
private final class MessageRelay: NSObject, WKScriptMessageHandler {
    private weak var microphone: KeyboardMicrophone?

    init(_ microphone: KeyboardMicrophone) {
        self.microphone = microphone
    }

    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
        if let body = message.body as? [String: Any] { microphone?.take(body) }
    }
}
