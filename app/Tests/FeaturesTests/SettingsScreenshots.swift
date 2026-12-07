import AppKit
import Client
import Foundation
import SwiftUI
import Testing
import UI

@testable import Features

/// Light and dark pictures of each Settings pane on the demo backend, for review (not a test: runs only when
/// `ROCI_SCREENSHOTS` names the folder to write them to). `ROCI_SCREENSHOTS=$PWD/../target/screenshots/settings swift
/// test --filter SettingsScreenshots`.
@MainActor @Suite(.serialized, .enabled(if: ProcessInfo.processInfo.environment["ROCI_SCREENSHOTS"] != nil))
struct SettingsScreenshots {
    static let panes: [SettingsPane] = [
        .providers, .defaultModels, .personalization, .mcp, .storage, .usage, .general, .notifications, .integrations,
        .shortcuts, .about,
    ]

    @Test func everyPane() async throws {
        let folder = URL(filePath: try #require(ProcessInfo.processInfo.environment["ROCI_SCREENSHOTS"]))
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let settings = SettingsViewModel(client: MockClient.demo(), appName: "Roci")
        await settings.load()
        for pane in Self.panes {
            settings.pane = pane
            for scheme in [ColorScheme.light, .dark] {
                let name = "\(pane.rawValue)-\(scheme == .light ? "light" : "dark").png"
                try render(SettingsPaneView(model: settings), scheme: scheme, to: folder.appending(path: name))
            }
        }
    }

    private func render(_ view: some View, scheme: ColorScheme, to url: URL) throws {
        // A pane's width, tall enough for its whole page.
        let size = NSSize(width: Layout.previewPaneWidth, height: 1400)
        let host = NSHostingView(
            rootView: NavigationStack { view }
                .frame(width: size.width, height: size.height)
                .environment(\.colorScheme, scheme)
                .motionStill(true))
        host.appearance = NSAppearance(named: scheme == .light ? .aqua : .darkAqua)
        host.frame = NSRect(origin: .zero, size: size)
        host.layoutSubtreeIfNeeded()
        RunLoop.main.run(until: Date().addingTimeInterval(0.8))
        let rep = try #require(host.bitmapImageRepForCachingDisplay(in: host.bounds))
        host.cacheDisplay(in: host.bounds, to: rep)
        try #require(rep.representation(using: .png, properties: [:])).write(to: url)
    }
}
