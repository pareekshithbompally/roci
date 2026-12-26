/// A key a `TokenField`'s owner may take before the text does.
public enum TokenFieldKey: Sendable {
    case up, down, left, right
    /// Return.
    case accept
    /// Tab.
    case complete
    /// Esc.
    case cancel
}
