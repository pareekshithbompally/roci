import Foundation

/// A chat's use of its model's context window after its last measured reply, as Rust decides it.
public struct ChatUsage: Sendable, Hashable {
    /// How full the window is, as the ring is tinted.
    public enum Level: Sendable, Hashable {
        case normal, warning, danger
    }

    public var window: Int
    public var used: Int
    /// `used` over `window`, 0 to 1.
    public var fraction: Double
    public var level: Level
    public var prompt: Int
    /// Of the prompt, read from the provider's cache.
    public var cached: Int
    public var reply: Int
    /// The chat's priced calls' total, dollars; nil when none has a price.
    public var cost: Double?
    public var unpricedCalls: Int

    public init(
        window: Int, used: Int, fraction: Double, level: Level, prompt: Int, cached: Int, reply: Int,
        cost: Double?, unpricedCalls: Int
    ) {
        self.window = window
        self.used = used
        self.fraction = fraction
        self.level = level
        self.prompt = prompt
        self.cached = cached
        self.reply = reply
        self.cost = cost
        self.unpricedCalls = unpricedCalls
    }
}
