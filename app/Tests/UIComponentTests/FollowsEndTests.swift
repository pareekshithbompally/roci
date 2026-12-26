import AppKit
import SwiftUI
import Testing

@testable import UI

/// The ↓ button is for words below the view: blank room kept under the last ones never counts as more.
@MainActor @Suite struct FollowsEndTests {
    @Test func blankRoomUnderTheLastWordsIsNotMoreToRead() async throws {
        let chat = Chat()
        let window = NSWindow(
            contentRect: CGRect(x: 0, y: 0, width: 600, height: Chat.view), styleMask: .borderless, backing: .buffered,
            defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = NSHostingView(rootView: ShortChat(chat: chat))
        window.orderBack(nil)
        defer { window.close() }

        // Its room reaches past the view, its words don't.
        try await Task.sleep(for: .milliseconds(300))
        #expect(chat.isAtEnd == false)
        #expect(chat.end?.shown == ShortChat.reply)
        // The reply grows past the view.
        chat.words = Chat.view
        try await Task.sleep(for: .milliseconds(300))
        #expect(chat.end?.shown == nil)
        // Read to its end.
        chat.scrollToEnd()
        try await Task.sleep(for: .milliseconds(300))
        #expect(chat.isAtEnd == true)
    }
}

@MainActor @Observable private final class Chat {
    static let view: CGFloat = 600
    var words: CGFloat = 100
    @ObservationIgnored var isAtEnd: Bool?
    @ObservationIgnored var end: ContentEnd?
    @ObservationIgnored var scrollToEnd: () -> Void = {}
}

/// A question's reply with room kept under it, a line over it as a voice conversation has.
private struct ShortChat: View {
    static let reply = "reply"
    let chat: Chat
    @State private var position = PagePlace.Spot.top.position

    var body: some View {
        ScrollView {
            LazyVStack(spacing: .zero) {
                Color.clear.frame(height: 60)
                Reply(chat: chat)
                    .endsContent(Self.reply, isLast: true)
                    .frame(minHeight: Chat.view, alignment: .top)
                    .id(Self.reply)
            }
            .scrollTargetLayout()
        }
        .followsEnd($position)
        .onScrollSettled { chat.isAtEnd = $0.isAtEnd }
        .onAppear { chat.scrollToEnd = { position.scrollTo(edge: .bottom) } }
    }
}

private struct Reply: View {
    let chat: Chat
    @Environment(\.contentEnd) private var end

    var body: some View {
        Color.clear.frame(height: chat.words).onAppear { chat.end = end }
    }
}
