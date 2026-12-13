import Foundation

/// Puts dictated words into another app, where the cursor was when the dictation started (`AnywhereDictation`). The
/// Mac's pastes through the clipboard the way Hex does; previews and tests use `PreviewTextInserter`.
@MainActor
public protocol TextInserter: AnyObject {
    /// The app the words go to: the one in front now, read when a dictation starts.
    func captureTarget() -> InsertTarget
    /// Pastes `text` into `target`'s app. `.pasted` only once that app has read it; otherwise the text is left on the
    /// clipboard, and the outcome says why.
    func insert(_ text: String, into target: InsertTarget) async -> InsertOutcome
}

/// The app a dictation started in.
public struct InsertTarget: Sendable, Equatable {
    public let processId: Int32?
    public let bundleId: String?

    public init(processId: Int32?, bundleId: String?) {
        self.processId = processId
        self.bundleId = bundleId
    }
}

/// Where a dictation's words went.
public enum InsertOutcome: Sendable, Equatable {
    case pasted
    case unpasted(UnpastedReason)
}

/// Why words couldn't be pasted; they stay on the clipboard and in Dictations either way.
public enum UnpastedReason: Sendable, Equatable {
    /// Accessibility, or on macOS 27.3 posting keys, isn't allowed.
    case noAccess
    /// No app was in front when the dictation started, or it has quit.
    case appGone
    /// The app was in the background and couldn't be brought back in time.
    case couldNotReturn
    /// A password field has secure input on: macOS drops posted keys.
    case secureInput
    /// The app never read the clipboard after ⌘V: no text field took the paste.
    case notRead
}

/// Hex's paste rules (`anomalyco/hex` `src/paste/pacing.rs`, `src/paste/macos.rs`, `src/paste/return_to_app.rs`), kept
/// apart from AppKit so they are tested once.
public enum PasteRules {
    /// The pause between ⌘V's key events for a local app: enough for the window server to stamp each in order.
    public static let localKeyGap: Duration = .milliseconds(3)
    /// The pause for remote desktop, screen sharing and VM clients, which track modifiers from their own event stream
    /// and can read a shortcut posted in one instant as its bare key.
    public static let remoteKeyGap: Duration = .milliseconds(15)
    /// How long the target has to read the clipboard after ⌘V before the paste counts as failed.
    public static let readDeadline: Duration = .seconds(2)
    /// After the target reads, the clipboard stays put this long before the user's comes back, so a reader that asks
    /// again (Electron, browsers) still gets the words.
    public static let restoreDelay: Duration = .milliseconds(500)
    /// Bringing the start app back: how long to wait for it, how often to check, and a settle once it's in front so
    /// its key window takes the paste.
    public static let returnTimeout: Duration = .milliseconds(500)
    public static let returnPoll: Duration = .milliseconds(10)
    public static let returnSettle: Duration = .milliseconds(50)
    /// After a ⌘V goes, the clipboard is the paste's alone this long: the next paste waits out what is left of it before
    /// touching the clipboard or posting keys (`src/paste/settle.rs`).
    public static let settle: Duration = .milliseconds(100)
    /// Typing into an app whose ⌘V can be dropped: as fast as the events post.
    public static let burstGap: Duration = .zero
    /// Chromium 155 and 156 can drop a ⌘V that races their own clipboard change notice, however long the paste waits
    /// first; fixed in 157 (`src/paste/macos/chromium.rs`). Apps embedding one get the words typed.
    static let racingChromium = 155...156

    /// Clients that forward keys from their own event stream.
    static let remoteClients = [
        "com.microsoft.rdc.macos", "com.microsoft.windowsapp", "com.apple.ScreenSharing", "com.philandro.anydesk",
        "com.amazon.workspaces",
    ]
    /// Vendor families whose viewers, consoles and VM windows all do.
    static let remoteFamilies = [
        "com.vmware.", "com.omnissa.", "com.parallels.", "com.utmapp.", "org.virtualbox.", "com.citrix.",
        "com.p5sys.jump.", "com.edovia.screens", "com.realvnc.", "com.teamviewer.", "tv.parsec.",
        "com.lemonmojo.royaltsx", "com.devolutions.", "com.splashtop.", "com.moonlight-stream.",
    ]
    /// Remote desktops that read a posted ⌘V as "v": they get the words typed.
    static let typingClients = ["com.microsoft.rdc.macos", "com.microsoft.windowsapp"]

    /// Whether `bundleId` names a remote desktop, screen sharing or VM client.
    public static func isRemote(_ bundleId: String?) -> Bool {
        guard let id = bundleId?.lowercased() else { return false }
        return remoteClients.contains { $0.lowercased() == id }
            || remoteFamilies.contains { id.hasPrefix($0.lowercased()) }
    }

    /// The gap between ⌘V's events for the app `bundleId` names; an app that can't be named gets the remote pace.
    public static func keyGap(_ bundleId: String?) -> Duration {
        bundleId != nil && !isRemote(bundleId) ? localKeyGap : remoteKeyGap
    }

    /// Whether the app gets the words typed instead of pasted.
    public static func types(_ bundleId: String?) -> Bool {
        guard let id = bundleId?.lowercased() else { return false }
        return typingClients.contains { $0.lowercased() == id }
    }

    /// Whether an app whose embedded Chromium frameworks hold `versions` (their `Versions` folder names) can drop ⌘V.
    /// Every version counts, so an update staged before a relaunch is covered; typing works in any version.
    public static func racesClipboard(versions: [String]) -> Bool {
        versions.contains { chromiumMajor($0).map(racingChromium.contains) ?? false }
    }

    /// The major of a Chromium framework version, `major.minor.build.patch`; nil for any other folder (Electron's `A`).
    static func chromiumMajor(_ version: String) -> Int? {
        let parts = version.split(separator: ".", omittingEmptySubsequences: false).map { Int($0) }
        guard parts.count == 4, let major = parts[0], !parts.contains(nil) else { return nil }
        return major
    }

    /// Whether the user's clipboard comes back after a paste: only when the target read the words and nothing else
    /// wrote to the clipboard since. Otherwise the words stay on it, so a late reader never gets the old clipboard
    /// and the user can still paste them.
    public static func restores(read: Bool, clipboardUnchanged: Bool) -> Bool {
        read && clipboardUnchanged
    }
}

/// Previews and tests: every paste lands, or `outcome` says otherwise.
@MainActor
public final class PreviewTextInserter: TextInserter {
    public var outcome: InsertOutcome = .pasted
    public private(set) var inserted: [String] = []

    public init() {}

    public func captureTarget() -> InsertTarget { InsertTarget(processId: 1, bundleId: "com.example.editor") }

    public func insert(_ text: String, into target: InsertTarget) async -> InsertOutcome {
        inserted.append(text)
        return outcome
    }
}
