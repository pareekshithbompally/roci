/// How a meeting step (transcribe, summarize) ended.
public enum StepOutcome: Sendable, Hashable {
    case done
    case refused
    case cancelled
    case failed(String)
}
