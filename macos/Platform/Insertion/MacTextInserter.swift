import AppKit
import Carbon.HIToolbox
import Features

/// The Mac's `TextInserter`, the way Hex pastes (`anomalyco/hex` `src/paste/`): back to the app the dictation started
/// in, ⌘V with the words offered lazily, and the paste counted only once that app reads them. The user's clipboard comes
/// back afterwards; when the words didn't land they stay on it instead, as an ordinary entry. Pastes go one at a time,
/// each after the last one's settle window; apps whose ⌘V can be dropped (remote desktops, Chromium 155 and 156) get the
/// words typed.
@MainActor
final class MacTextInserter: TextInserter {
    private let pasteboard = DictationPasteboard()
    /// The paste whose restore is still due: the user's own clipboard it saved, and the clipboard's change count once its
    /// words were written. A paste made while those words are still there keeps that original (Hex's generation guard,
    /// `src/paste/clipboard_restore.rs`), so back-to-back dictations never save one another as the user's clipboard.
    private var pending: (original: DictationPasteboard.Snapshot, written: Int)?
    /// How often the wait for the target's read checks.
    private static let readPoll: Duration = .milliseconds(20)
    /// The paste before this one: each waits for it to finish, so two never share the clipboard (Hex's one output
    /// worker, `src/parakeet.rs`).
    private var queue: Task<Void, Never>?
    /// When the last ⌘V went, for the settle window (`PasteRules.settle`).
    private var lastPosted: ContinuousClock.Instant?
    /// The app last checked for a racing Chromium, by process: its frameworks can't change until it relaunches.
    private var chromium: (pid: Int32, races: Bool)?

    func captureTarget() -> InsertTarget {
        let app = NSWorkspace.shared.frontmostApplication
        return InsertTarget(processId: app?.processIdentifier, bundleId: app?.bundleIdentifier)
    }

    func insert(_ text: String, into target: InsertTarget) async -> InsertOutcome {
        let previous = queue
        let turn = Task {
            await previous?.value
            let outcome = await paste(text, into: target)
            if case .unpasted(let reason) = outcome, reason != .notRead { pasteboard.keep(text) }
            return outcome
        }
        queue = Task { _ = await turn.value }
        return await turn.value
    }

    private func paste(_ text: String, into target: InsertTarget) async -> InsertOutcome {
        // Both grants before anything touches the clipboard.
        guard InsertionAccess.granted else { return .unpasted(.noAccess) }
        guard let pid = target.processId, let app = NSRunningApplication(processIdentifier: pid), !app.isTerminated
        else { return .unpasted(.appGone) }
        guard await bringToFront(app) else { return .unpasted(.couldNotReturn) }
        // A password field turns secure input on, and macOS drops posted keys.
        guard !IsSecureEventInputEnabled() else { return .unpasted(.secureInput) }
        await settle()

        let gap = PasteRules.keyGap(target.bundleId)
        if PasteRules.types(target.bundleId) {
            await KeyPoster.type(text, gap: gap)
            return .pasted
        }
        if racesClipboard(app) {
            await KeyPoster.type(text, gap: PasteRules.burstGap)
            return .pasted
        }
        let changeCount = pasteboard.changeCount
        let saved = pending.flatMap { $0.written == changeCount ? $0.original : nil } ?? pasteboard.snapshot()
        let lazy = pasteboard.offer(text)
        let written = pasteboard.changeCount
        pending = (saved, written)
        defer { if pending?.written == written { pending = nil } }
        let posted = await KeyPoster.paste(gap: gap)
        lastPosted = .now
        guard posted else {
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
        // A plain activate raises it from the background (tested on macOS 27.2; Hex still passes the deprecated
        // ignoring-other-apps option, which Apple says has no effect since macOS 14).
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

    /// Waits out what is left of the last ⌘V's settle window.
    private func settle() async {
        guard let lastPosted else { return }
        let left = lastPosted.advanced(by: PasteRules.settle) - .now
        if left > .zero { try? await Task.sleep(for: left) }
    }

    /// Whether `app` embeds a Chromium whose ⌘V can be dropped: its `Contents/Frameworks/<Name> Framework.framework/
    /// Versions` folders, read once per process.
    private func racesClipboard(_ app: NSRunningApplication) -> Bool {
        if let chromium, chromium.pid == app.processIdentifier { return chromium.races }
        let files = FileManager.default
        let frameworks = app.bundleURL?.appending(path: "Contents/Frameworks")
        let names = frameworks.flatMap { try? files.contentsOfDirectory(atPath: $0.path) } ?? []
        let versions = names.filter { $0.hasSuffix("Framework.framework") }.flatMap { name in
            (frameworks.flatMap { try? files.contentsOfDirectory(atPath: $0.appending(path: "\(name)/Versions").path) })
                ?? []
        }
        let races = PasteRules.racesClipboard(versions: versions)
        chromium = (app.processIdentifier, races)
        return races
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
