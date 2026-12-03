import Client
import Foundation
import FoundationModels

/// Apple's on-device model through FoundationModels: availability, guided generation, streamed chat, cancel by the
/// backend's request id. Runs off the main actor (ADR 0020).
final class FoundationOnDeviceModel: OnDeviceModel {
    private let requests = RunningRequests<UInt64>()

    func availability() -> OnDeviceAvailability {
        switch SystemLanguageModel.default.availability {
        case .available: .available
        case .unavailable(.deviceNotEligible): .deviceNotEligible
        case .unavailable(.appleIntelligenceNotEnabled): .appleIntelligenceOff
        case .unavailable(.modelNotReady): .modelNotReady
        case .unavailable: .unknown
        }
    }

    func contextSize() -> Int {
        SystemLanguageModel.default.contextSize
    }

    func generate(requestId: UInt64, instructions: String, prompt: String, schema: String?) async throws -> String {
        try await run(requestId) {
            let model = SystemLanguageModel(useCase: .general, guardrails: .permissiveContentTransformations)
            let session = LanguageModelSession(model: model, instructions: instructions)
            let options = GenerationOptions(temperature: 0.2)
            guard let schema, !schema.isEmpty else {
                return try await session.respond(to: prompt, options: options).content
            }
            let response = try await session.respond(
                to: prompt, schema: try OutputSchema.generationSchema(from: schema), options: options)
            return response.content.jsonString
        }
    }

    /// Streams the reply to the last turn after the earlier ones. Each snapshot is the whole text so far, so only its
    /// new end is sent, counted in Unicode scalars: a combining mark or emoji modifier can join the last character.
    func stream(
        requestId: UInt64, instructions: String, turns: [OnDeviceTurn], onPiece: @escaping @Sendable (String) -> Bool
    ) async throws {
        guard let prompt = turns.last, prompt.role == .user else {
            throw OnDeviceModelError.failed("the last turn must be the user's")
        }
        let history = Self.transcript(instructions: instructions, turns: turns.dropLast())
        try await run(requestId) {
            let session = LanguageModelSession(model: SystemLanguageModel.default, transcript: history)
            var sent = 0
            for try await snapshot in session.streamResponse(to: prompt.text) {
                let scalars = snapshot.content.unicodeScalars
                guard scalars.count > sent else { continue }
                guard onPiece(String(String.UnicodeScalarView(scalars.dropFirst(sent)))) else { return }
                sent = scalars.count
            }
        }
    }

    func cancel(requestId: UInt64) {
        requests.cancel(requestId)
    }

    /// Runs `work` as request `id`, so `cancel(requestId:)` stops it; maps the framework's failures.
    private func run<T: Sendable>(_ id: UInt64, _ work: @escaping @Sendable () async throws -> T) async throws -> T {
        let task = Task.detached(priority: .utility, operation: work)
        guard requests.begin(id, stop: { task.cancel() }) else {
            task.cancel()
            throw OnDeviceModelError.failed("cancelled")
        }
        defer { requests.end(id) }
        do {
            return try await task.value
        } catch {
            throw Self.mapped(error)
        }
    }

    private static func transcript(instructions: String, turns: ArraySlice<OnDeviceTurn>) -> FoundationModels.Transcript
    {
        let lead: [FoundationModels.Transcript.Entry] =
            instructions.isEmpty
            ? [] : [.instructions(.init(segments: [segment(instructions)], toolDefinitions: []))]
        let history: [FoundationModels.Transcript.Entry] = turns.map { turn in
            switch turn.role {
            case .user: .prompt(.init(segments: [segment(turn.text)]))
            case .assistant: .response(.init(assetIDs: [], segments: [segment(turn.text)]))
            }
        }
        return FoundationModels.Transcript(entries: lead + history)
    }

    private static func segment(_ text: String) -> FoundationModels.Transcript.Segment {
        .text(.init(content: text))
    }

    private static func mapped(_ error: any Error) -> OnDeviceModelError {
        switch error {
        case let error as OnDeviceModelError: error
        case LanguageModelSession.GenerationError.exceededContextWindowSize(let context):
            .contextWindow(context.debugDescription)
        case LanguageModelSession.GenerationError.refusal(_, let context): .refused(context.debugDescription)
        case LanguageModelSession.GenerationError.guardrailViolation(let context): .refused(context.debugDescription)
        case LanguageModelSession.GenerationError.assetsUnavailable(let context): .unavailable(context.debugDescription)
        case is CancellationError: .failed("cancelled")
        default: .failed(error.localizedDescription)
        }
    }
}
