import AppKit
import Carbon.HIToolbox
import Features

/// The Mac's `TextInserter`, the way Hex pastes (`anomalyco/hex` `src/paste/`): back to the app the dictation started
/// in, ⌘V with the words offered lazily, and the paste counted only once that app reads them. The user's clipboard comes
/// back afterwards; when the words didn't land they stay on it instead, as an ordinary entry.
@MainActor
final class MacTextInserter: TextInserter {
    private let pasteboard = DictationPasteboard()
    /// How often the wait for the target's read checks.
    private static let readPoll: Duration = .milliseconds(20)

    func captureTarget() -> InsertTarget {
        let app = NSWorkspace.shared.frontmostApplication
        return InsertTarget(processId: app?.processIdentifier, bundleId: app?.bundleIdentifier)
    }

    func insert(_ text: String, into target: InsertTarget) async -> InsertOutcome {
        let outcome = await paste(text, into: target)
        if case .unpasted(let reason) = outcome, reason != .notRead { pasteboard.keep(text) }
        return outcome
    }

    private func paste(_ text: String, into target: InsertTarget) async -> InsertOutcome {
        // Both grants before anything touches the clipboard.
        guard InsertionAccess.granted else { return .unpasted(.noAccess) }
        guard let pid = target.processId, let app = NSRunningApplication(processIdentifier: pid), !app.isTerminated
        else { return .unpasted(.appGone) }
        guard await bringToFront(app) else { return .unpasted(.couldNotReturn) }
        // A password field turns secure input on, and macOS drops posted keys.
        guard !IsSecureEventInputEnabled() else { return .unpasted(.secureInput) }

        let gap = PasteRules.keyGap(target.bundleId)
        if PasteRules.types(target.bundleId) {
            await KeyPoster.type(text, gap: gap)
            return .pasted
        }
        let saved = pasteboard.snapshot()
        let lazy = pasteboard.offer(text)
        let written = pasteboard.changeCount
        guard await KeyPoster.paste(gap: gap) else {
            pasteboard.keep(text)
            return .unpasted(.notRead)
        }
        let read = await waitForRead(lazy)
        guard read else {
            // Nothing took it: the words become an ordinary entry, so they outlive this app and can be pasted by hand.
            if pasteboard.changeCount == written { pasteboard.keep(text) }
            return .unpasted(.notRead)
        }
        try? await Task.sleep(for: PasteRules.restoreDelay)
        if PasteRules.restores(read: read, clipboardUnchanged: pasteboard.changeCount == written) {
            pasteboard.restore(saved)
        }
        return .pasted
    }

    /// Brings `app` back in front if another came forward while the user spoke; false when that can't be confirmed in
    /// time. Roci itself, or an app already in front, needs nothing.
    private func bringToFront(_ app: NSRunningApplication) async -> Bool {
        let front = { NSWorkspace.shared.frontmostApplication?.processIdentifier }
        if app.processIdentifier == ProcessInfo.processInfo.processIdentifier || front() == app.processIdentifier {
            return true
        }
        _ = app.activate(options: [])
        let clock = ContinuousClock()
        let deadline = clock.now.advanced(by: PasteRules.returnTimeout)
        while clock.now < deadline {
            if front() == app.processIdentifier {
                try? await Task.sleep(for: PasteRules.returnSettle)
                return true
            }
            try? await Task.sleep(for: PasteRules.returnPoll)
        }
        return false
    }

    /// Waits up to `PasteRules.readDeadline` for the target to ask for the words.
    private func waitForRead(_ lazy: LazyText) async -> Bool {
        let clock = ContinuousClock()
        let deadline = clock.now.advanced(by: PasteRules.readDeadline)
        while clock.now < deadline {
            if lazy.read { return true }
            try? await Task.sleep(for: Self.readPoll)
        }
        return lazy.read
    }
}
