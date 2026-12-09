import Foundation

/// A pipeline step: the one a meeting goes on with, as Rust decides it.
public enum MeetingStep: Sendable, Hashable {
    case transcribe
    case summarize
}
