import AppKit
import Client
import SwiftUI
import Testing
import UI

@testable import Features

/// However a question is sent, one motion takes it to the top of the conversation, and it rests in the same place.
/// Skipped while the display is off: nothing animates then.
@MainActor @Suite(.enabled(if: CGDisplayIsAsleep(CGMainDisplayID()) == 0)) struct SentQuestionTests {
    enum Way: CaseIterable { case typed, dictatedThenSent, dictatedAndSent }

    /// Where a question is sent from: the Ask panel at its end, or a page scrolled up.
    enum Place: CaseIterable, Sendable { case panel, page }

    /// Enough to fill the words' six lines over the composer.
    private static let words = String(repeating: "The launch moves because Maya wants another week. ", count: 9)

    @Test(arguments: Place.allCases) func everySendRisesTheSame(from place: Place) async throws {
        var rests: [CGFloat] = []
        for way in Way.allCases {
            let page = try await ChatPage(
                width: place == .panel ? Layout.paneWidth : Layout.previewPaneWidth, words: Self.words)
            defer { page.close() }
            if place == .page { page.scrollUp() }
            try await page.pause(0.3)
            let path = try await page.send(Self.words, way)
            let trace = "\(way) from the \(place): \(path.map { "\(Int($0.y))/\(Int($0.height))" })"
            // From its first step on, the view keeps its height and the question only goes up.
            let moving = path.dropFirst()
            #expect(moving.count > 3, "it glides; \(trace)")
            #expect(Set(moving.map { $0.height.rounded() }).count == 1, "the view changed height; \(trace)")
            #expect(zip(moving, moving.dropFirst()).allSatisfy { $0.y <= $1.y + 1 }, "it went back; \(trace)")
            try await page.pause(0.5)
            rests.append(try #require(page.offset))
        }
        #expect(rests.allSatisfy { abs($0 - rests[0]) <= 1 }, "they rest apart: \(rests)")
    }
}

/// A saved chat on screen, as the app shows it.
@MainActor private final class ChatPage {
    let chat: ChatViewModel
    private let voice: VoiceViewModel
    private let window: NSWindow

    init(width: CGFloat, words: String) async throws {
        let client = MockClient.demo()
        client.update { $0.dictationText = words }
        chat = ChatViewModel(client: client, sessionId: "chat-launch")
        voice = VoiceViewModel(client: client, system: PreviewSystemServices())
        window = NSWindow(
            contentRect: CGRect(x: 0, y: 0, width: width, height: Layout.previewWindowHeight), styleMask: .borderless,
            backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = NSHostingView(rootView: ChatView(model: chat, appName: "App", voice: voice))
        window.orderBack(nil)
        try await pause(0.6)
        // A turn more, enough to scroll.
        chat.draft = TokenText("What slipped?")
        chat.send()
        while chat.isStreaming { try await pause(0.05) }
        try await pause(0.5)
    }

    func close() { window.close() }
    func pause(_ seconds: Double) async throws { try await Task.sleep(for: .seconds(seconds)) }

    /// The conversation: the tallest scroll view.
    private var scroll: NSScrollView? {
        func all(_ view: NSView) -> [NSScrollView] {
            (view as? NSScrollView).map { [$0] } ?? view.subviews.flatMap(all)
        }
        return window.contentView.map(all)?.max { $0.frame.height < $1.frame.height }
    }

    /// How far down the conversation is scrolled.
    var offset: CGFloat? { scroll?.contentView.bounds.minY }

    func scrollUp() {
        guard let scroll else { return }
        scroll.contentView.scroll(to: CGPoint(x: 0, y: max(scroll.contentView.bounds.minY - 300, 0)))
        scroll.reflectScrolledClipView(scroll.contentView)
    }

    /// Sends `words`, and says where the conversation was on the way: its offset and its view's height, each change once.
    func send(_ words: String, _ way: SentQuestionTests.Way) async throws -> [CGRect] {
        let before = chat.sentQuestion
        switch way {
        case .typed:
            chat.draft = TokenText(words)
            try await pause(0.3)
            chat.send()
        case .dictatedThenSent:
            await voice.start(into: chat)
            try await pause(1)
            voice.stop(.box)
            while voice.isActive { try await pause(0.05) }
            try await pause(0.5)
            chat.send()
        case .dictatedAndSent:
            await voice.start(into: chat)
            try await pause(1)
            voice.stop(.send)
        }
        while chat.sentQuestion == before { await Task.yield() }
        var path: [CGRect] = []
        for _ in 0..<80 {
            if let seen = scroll?.contentView.bounds, path.last != seen { path.append(seen) }
            try await pause(0.01)
        }
        return path
    }
}

extension CGRect {
    fileprivate var y: CGFloat { minY }
}
