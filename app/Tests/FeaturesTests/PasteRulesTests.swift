import Testing

@testable import Features

/// Hex's paste rules: how fast ⌘V goes, who gets typed text, and when the user's clipboard comes back.
@Suite struct PasteRulesTests {
    // T1: remote desktop, screen sharing and VM clients get the slow pace, and an app that can't be named does too;
    // only Microsoft's remote desktops get the words typed.
    @Test func paceAndTypingFollowTheAppInFront() {
        let cases: [(String?, Duration, Bool)] = [
            ("com.apple.TextEdit", PasteRules.localKeyGap, false),
            ("com.google.Chrome", PasteRules.localKeyGap, false),
            ("com.apple.ScreenSharing", PasteRules.remoteKeyGap, false),
            ("com.parallels.desktop.console", PasteRules.remoteKeyGap, false),
            ("com.microsoft.rdc.macos", PasteRules.remoteKeyGap, true),
            (nil, PasteRules.remoteKeyGap, false),
        ]
        for (bundleId, gap, types) in cases {
            #expect(PasteRules.keyGap(bundleId) == gap, "\(bundleId ?? "nil")")
            #expect(PasteRules.types(bundleId) == types, "\(bundleId ?? "nil")")
        }
    }

    // T2: the clipboard comes back only after the target read the words and nobody wrote to it since.
    @Test func theClipboardComesBackOnlyAfterARead() {
        #expect(PasteRules.restores(read: true, clipboardUnchanged: true))
        #expect(!PasteRules.restores(read: true, clipboardUnchanged: false))
        #expect(!PasteRules.restores(read: false, clipboardUnchanged: true))
    }

    // T3: only a Chromium 155 or 156 framework, in any of an app's staged versions, gets the words typed (Hex's
    // `chromium.rs` cases); Electron's `A` and other folders never count.
    @Test func racingChromiumIsReadFromItsFrameworkVersions() {
        #expect(PasteRules.racesClipboard(versions: ["155.0.8059.40"]))
        #expect(PasteRules.racesClipboard(versions: ["154.0.1.2", "156.0.8078.48"]))
        #expect(!PasteRules.racesClipboard(versions: ["157.0.1.2"]))
        #expect(!PasteRules.racesClipboard(versions: ["A", "Current"]))
        #expect(!PasteRules.racesClipboard(versions: ["155.0", "155.0.1.x"]))
        #expect(!PasteRules.racesClipboard(versions: []))
    }
}
