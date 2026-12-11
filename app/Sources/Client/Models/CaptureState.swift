/// Whether a recording's capture source stopped delivering audio or came back.
public enum CaptureState: Sendable, Hashable {
    case dropped
    case restored
}
