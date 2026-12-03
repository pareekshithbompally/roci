/// Apple's on-device language model (FoundationModels), implemented by the Mac app.
public protocol OnDeviceModel: AnyObject, Sendable {
    func availability() -> OnDeviceAvailability
    /// The model's context window, in tokens.
    func contextSize() -> Int
    /// One answer; `schema` (JSON Schema text) asks for guided JSON output. Throws `OnDeviceModelError`.
    func generate(requestId: UInt64, instructions: String, prompt: String, schema: String?) async throws -> String
    /// Streams the reply to `onPiece` until done; `onPiece` returns false when the reader stopped listening.
    /// Throws `OnDeviceModelError`.
    func stream(
        requestId: UInt64, instructions: String, turns: [OnDeviceTurn], onPiece: @escaping @Sendable (String) -> Bool
    ) async throws
    func cancel(requestId: UInt64)
}
