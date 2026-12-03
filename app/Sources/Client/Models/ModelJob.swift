public enum ModelJob: String, Sendable, Hashable, CaseIterable {
    case chat
    case transcribe
    case speak
    case image
    case embed
}
