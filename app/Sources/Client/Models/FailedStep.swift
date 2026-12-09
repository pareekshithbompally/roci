import Foundation

/// The pipeline step a meeting failed at.
public enum FailedStep: Sendable, Hashable {
    case record
    case transcribe
    case summarize
}
