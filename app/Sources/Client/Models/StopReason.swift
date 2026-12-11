/// Why a recording stopped by itself: the recording check went unanswered after `minutes` with nothing heard.
public enum StopReason: Sendable, Hashable {
    case silence(minutes: Int)
}
