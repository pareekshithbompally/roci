import Foundation

/// One piece of a chat message, in order (the stored AI SDK parts, ADR 0015).
public enum ChatPart: Sendable, Hashable {
    case text(String)
    case reasoning(String)
    case tool(ToolCall)
    case source(WebSource)
    /// A new step began (after tool calls): the views may separate steps.
    case stepStart
    /// The meetings @-mentioned with a question, by id (messages saved before ids were kept have none).
    case mentions([String])
    /// A file sent with a question.
    case file(AttachedFile)

    /// The parts of a stored message's `data`; unknown parts are skipped.
    static func parse(data: String?) -> (parts: [ChatPart], metadata: [String: Any]) {
        guard let data, let object = (try? JSONSerialization.jsonObject(with: Data(data.utf8))) as? [String: Any]
        else { return ([], [:]) }
        let raw = object["parts"] as? [[String: Any]] ?? []
        let parts = raw.compactMap(part)
        return (parts, object["metadata"] as? [String: Any] ?? [:])
    }

    private static func part(_ raw: [String: Any]) -> ChatPart? {
        guard let type = raw["type"] as? String else { return nil }
        switch type {
        case "text": return (raw["text"] as? String).map(ChatPart.text)
        case "reasoning": return (raw["text"] as? String).map(ChatPart.reasoning)
        case "step-start": return .stepStart
        case "data-meetings":
            let ids = (raw["data"] as? [String: Any])?["ids"] as? [String] ?? []
            return ids.isEmpty ? nil : .mentions(ids)
        case "file":
            guard let url = raw["url"] as? String else { return nil }
            return .file(
                AttachedFile(
                    path: url, filename: raw["filename"] as? String ?? "", mediaType: raw["mediaType"] as? String ?? "")
            )
        case "source-url":
            guard let url = raw["url"] as? String else { return nil }
            return .source(WebSource(url: url, title: raw["title"] as? String))
        default:
            guard type.hasPrefix("tool-"), let id = raw["toolCallId"] as? String else { return nil }
            let input = raw["input"].flatMap {
                try? JSONSerialization.data(withJSONObject: $0, options: [.fragmentsAllowed])
            }
            var call = ToolCall(
                id: id, name: String(type.dropFirst("tool-".count)),
                inputJson: input.map { String(decoding: $0, as: UTF8.self) } ?? "{}")
            if let output = raw["output"] as? [String: Any] {
                call.output = ToolCall.Output(
                    content: output["content"] as? String ?? "", isError: output["isError"] as? Bool ?? false,
                    meta: output["meta"].flatMap(ToolResultMeta.decode))
            }
            return .tool(call)
        }
    }
}
