import Foundation

/// Where a local model's load is before a reply can start, as far as its runtime reports it.
public struct ModelLoad: Sendable, Hashable {
    /// Its main weights, its draft model or its vision/audio projector loading, then loaded (the prompt is read next).
    public enum Stage: Sendable, Hashable {
        case weights, draft, projector, loaded
    }

    public var stage: Stage
    /// 0–100; nil when the runtime gives no fraction, and once loaded.
    public var percent: Int?

    public init(stage: Stage, percent: Int? = nil) {
        self.stage = stage
        self.percent = percent
    }
}
