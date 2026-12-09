import Foundation

/// Where a meeting is, as Rust decides it: recording, waiting for or running a step, ready, or failed at a step.
public enum MeetingPhase: Sendable, Hashable {
    case recording
    case captured
    case transcribing
    case transcribed
    case summarizing
    case ready
    /// `needsSetup`: setting up AI (a model or key) fixes it.
    case failed(step: FailedStep, error: String, needsSetup: Bool)
}
