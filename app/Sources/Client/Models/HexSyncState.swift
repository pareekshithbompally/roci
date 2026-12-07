import Foundation

/// What the Hex meeting watcher is doing (Rust reports it).
public enum HexWatchState: Sendable, Hashable {
    /// New meetings arrive as they finish.
    case live
    /// Hex runs, but its Labs › "Meeting finished event" is off.
    case labsOff
    /// Hex isn't running; waiting for it.
    case waiting
}

/// The Hex row's state: the meeting watcher, and the last catch-up (Rust runs both).
public struct HexSyncState: Sendable, Hashable {
    /// nil until the watcher reports (the switch is off, or it is starting).
    public var watch: HexWatchState?
    public var syncing: Bool
    public var lastSyncedAt: Date?
    /// Meetings the last catch-up couldn't import; the next one tries them again.
    public var failed: Int
    /// Why the last catch-up didn't run.
    public var error: String?

    public init(
        watch: HexWatchState? = nil, syncing: Bool = false, lastSyncedAt: Date? = nil, failed: Int = 0,
        error: String? = nil
    ) {
        self.watch = watch
        self.syncing = syncing
        self.lastSyncedAt = lastSyncedAt
        self.failed = failed
        self.error = error
    }
}
