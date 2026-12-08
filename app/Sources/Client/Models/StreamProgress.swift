import Foundation

/// A local model's load before a reply can start, as far as its runtime reports it.
public struct StreamProgress: Sendable, Hashable {
    /// What is loading: the model's main weights, its draft model or its vision/audio projector.
    public enum Stage: Sendable, Hashable {
        case weights, draft, projector
    }

    public var stage: Stage
    /// 0–100; nil when the runtime gives no fraction.
    public var percent: Int?

    public init(stage: Stage, percent: Int? = nil) {
        self.stage = stage
        self.percent = percent
    }
}
