import AppKit
import SwiftUI
import Testing

@testable import UI

/// A lazy list finds its real height in the frame it opens in: the last report is the one that must arrive.
@MainActor @Suite struct ScrollReaderTests {
    @Test(arguments: [10, 30, 200]) func aListAtItsEndIsKnownToBeThere(rows: Int) async throws {
        let seen = Seen()
        let window = NSWindow(
            contentRect: CGRect(x: 0, y: 0, width: 680, height: 648), styleMask: .borderless, backing: .buffered,
            defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = NSHostingView(rootView: UnevenList(rows: rows, seen: seen))
        window.orderBack(nil)
        defer { window.close() }

        try await Task.sleep(for: .milliseconds(300))
        #expect(seen.isAtEnd == true)
        seen.scroll(.top)
        try await Task.sleep(for: .milliseconds(300))
        #expect(seen.isAtEnd == false)
        seen.scroll(.bottom)
        try await Task.sleep(for: .milliseconds(300))
        #expect(seen.isAtEnd == true)
    }
}

@MainActor private final class Seen {
    var isAtEnd: Bool?
    var scroll: (Edge) -> Void = { _ in }
}

/// Rows of uneven height, as turns are.
private struct UnevenList: View {
    let rows: Int
    let seen: Seen
    @State private var position = PagePlace.Spot.end.position

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: .zero) {
                ForEach(0..<rows, id: \.self) { row in
                    VStack(alignment: .leading) {
                        Text("Turn \(row)").font(.headline)
                        Text(String(repeating: "words and more words ", count: row.isMultiple(of: 2) ? 3 : 40))
                    }
                    .padding(.top, 32)
                    .id("\(row)")
                }
            }
            .scrollTargetLayout()
            .padding(.bottom, 24)
        }
        .scrollPosition($position)
        .onAppear {
            position.scrollTo(edge: .bottom)
            seen.scroll = { position.scrollTo(edge: $0) }
        }
        .onScrollSettled { seen.isAtEnd = $0.isAtEnd }
    }
}
