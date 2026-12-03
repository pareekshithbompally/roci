import Foundation

public struct SpeechModelOption: Sendable, Hashable {
    public var provider: String
    public var model: String
    public var label: String
    public var ready: Bool
    public var live: Bool
    public var hint: String?

    public init(
        provider: String,
        model: String,
        label: String,
        ready: Bool,
        live: Bool,
        hint: String? = nil
    ) {
        self.provider = provider
        self.model = model
        self.label = label
        self.ready = ready
        self.live = live
        self.hint = hint
    }
}
