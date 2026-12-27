import SwiftUI
import WebKit

/// The app's one web view: one page given as text, shut in. It has no network, keeps no data and has no way into
/// the app; it loads only the files it is handed, and a link opens in the default browser once the person agrees.
public struct SandboxedWebView: View {
    private let html: String
    private let reloads: Int
    private let file: @Sendable (String) async -> Data?
    @State private var page: WebPage?
    @State private var hasFailed = false
    @State private var retries = 0
    /// A link the page wants opened, held until the person agrees: a page can click its own links.
    @State private var asked: URL?
    @Environment(\.openURL) private var openURL

    /// `file` gives a file the page loads beside it, by its name; `reloads` rises to load the page afresh.
    public init(_ html: String, reloads: Int = 0, file: @escaping @Sendable (String) async -> Data?) {
        self.html = html
        self.reloads = reloads
        self.file = file
    }

    public var body: some View {
        // A stack, not a group: it is there before the page is, so the load below has something to start from.
        ZStack {
            if hasFailed {
                FailureNote(
                    String(localized: "This page stopped working."),
                    action: (title: String(localized: "Reload"), run: { retries += 1 })
                )
                .padding(Spacing.large)
            } else if let page {
                WebView(page)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .task(id: Shown(html: html, loads: reloads + retries)) { await show() }
        .alert(
            String(localized: "Open this link in your browser?"),
            isPresented: Binding(get: { asked != nil }, set: { if !$0 { asked = nil } }), presenting: asked
        ) { url in
            Button(String(localized: "Open")) { openURL(url) }
            Button(String(localized: "Cancel"), role: .cancel) {}
        } message: { url in
            Text(verbatim: url.absoluteString)
        }
    }

    /// Loads the page in a fresh process, then waits on it: a failed load or an ended process shows the note.
    private func show() async {
        hasFailed = false
        guard let scheme = URLScheme(SandboxedPage.scheme), let home = URL(string: "\(SandboxedPage.scheme)://page/")
        else {
            hasFailed = true
            return
        }
        var configuration = WebPage.Configuration()
        configuration.websiteDataStore = .nonPersistent()
        configuration.urlSchemeHandlers[scheme] = SandboxedPage(html: html, file: file)
        configuration.deviceSensorAuthorization = WebPage.DeviceSensorAuthorization(decision: .deny)
        configuration.userContentController.addUserScript(SandboxedPage.closesPeers)
        configuration.userContentController.addUserScript(SandboxedPage.fitsScreen)
        let page = WebPage(configuration: configuration, navigationDecider: SandboxedLinks(ask: { asked = $0 }))
        self.page = page
        do {
            for try await _ in page.load(URLRequest(url: home)) {}
            for try await _ in page.navigations {}
        } catch {
            if !Task.isCancelled { hasFailed = true }
        }
    }

    /// What is on screen: another page, or the same one loaded again.
    private struct Shown: Hashable {
        let html: String
        let loads: Int
    }
}

/// Serves the page and the files beside it, each under a policy that lets nothing in from anywhere else.
private struct SandboxedPage: URLSchemeHandler {
    static let scheme = "sandboxed-page"
    /// Scripts and styles from the page and its own files only; pictures and sound only as data; no requests at all.
    private static let policy = [
        "default-src 'none'", "script-src \(scheme): 'unsafe-inline' 'unsafe-eval'",
        "style-src \(scheme): 'unsafe-inline'", "img-src data: blob:", "media-src data: blob:", "font-src data:",
        "connect-src 'none'", "frame-src 'none'", "form-action 'none'", "base-uri 'none'",
    ].joined(separator: "; ")

    /// Peer connections answer to no policy, so every frame starts without them.
    @MainActor static let closesPeers = WKUserScript(
        source: """
            for (const name of ["RTCPeerConnection", "webkitRTCPeerConnection", "RTCDataChannel"]) {
                Object.defineProperty(window, name, { value: undefined, writable: false, configurable: false });
            }
            """, injectionTime: .atDocumentStart, forMainFrameOnly: false)

    /// A page that names no width is laid out at the screen's: an iPhone takes it for a desktop page otherwise.
    @MainActor static let fitsScreen = WKUserScript(
        source: """
            if (!document.querySelector('meta[name="viewport"]')) {
                const meta = document.createElement("meta");
                meta.name = "viewport";
                meta.content = "width=device-width, initial-scale=1";
                document.head.append(meta);
            }
            """, injectionTime: .atDocumentEnd, forMainFrameOnly: true)

    let html: String
    let file: @Sendable (String) async -> Data?

    func reply(for request: URLRequest) -> AsyncThrowingStream<URLSchemeTaskResult, any Error> {
        AsyncThrowingStream { continuation in
            let reading = Task {
                guard let url = request.url, let (data, type) = await read(url),
                    let response = HTTPURLResponse(
                        url: url, statusCode: 200, httpVersion: nil,
                        headerFields: ["Content-Type": type, "Content-Security-Policy": Self.policy])
                else {
                    continuation.finish(throwing: URLError(.fileDoesNotExist))
                    return
                }
                continuation.yield(.response(response))
                continuation.yield(.data(data))
                continuation.finish()
            }
            continuation.onTermination = { _ in reading.cancel() }
        }
    }

    /// The page at the root, else a file beside it by its name, each with its type.
    private func read(_ url: URL) async -> (Data, String)? {
        if url.path.isEmpty || url.path == "/" { return (Data(html.utf8), "text/html; charset=utf-8") }
        let type = url.pathExtension == "css" ? "text/css" : "text/javascript"
        return await file(url.lastPathComponent).map { ($0, type) }
    }
}

/// Keeps the page where it is: a web link is handed over to be asked about, and nothing else leaves.
private struct SandboxedLinks: WebPage.NavigationDeciding {
    let ask: @MainActor (URL) -> Void

    mutating func decidePolicy(
        for action: WebPage.NavigationAction, preferences: inout WebPage.NavigationPreferences
    ) async -> WKNavigationActionPolicy {
        guard let url = action.request.url else { return .cancel }
        if url.scheme == SandboxedPage.scheme { return .allow }
        let isWebLink = url.scheme == "https" || url.scheme == "http"
        if isWebLink, action.navigationType == .linkActivated { ask(url) }
        return .cancel
    }
}

#Preview("SandboxedWebView", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
    SandboxedWebView("<h1>Orbit</h1><p>A page of its own, with no way out.</p><button>Step</button>") { _ in nil }
}
