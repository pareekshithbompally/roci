import Foundation

/// A provider row's `data` JSON (its settings and saved models), edited without losing any field this app doesn't
/// know (ADR 0015). It keeps the JSON text and opens it only to read or change the models.
public struct ProviderData: Sendable, Hashable {
    /// The JSON to save.
    public private(set) var json: String

    public init(json: String?) {
        self.json = json ?? "{}"
    }

    /// The saved models' ids, in order.
    public var modelIds: [String] {
        Self.models(in: object).compactMap { $0["id"] as? String }
    }

    public mutating func addModel(_ id: String) {
        guard !modelIds.contains(id) else { return }
        change { $0["models"] = Self.models(in: $0) + [["id": id]] }
    }

    public mutating func removeModel(_ id: String) {
        change { $0["models"] = Self.models(in: $0).filter { $0["id"] as? String != id } }
    }

    private var object: [String: Any] {
        (try? JSONSerialization.jsonObject(with: Data(json.utf8))) as? [String: Any] ?? [:]
    }

    private mutating func change(_ edit: (inout [String: Any]) -> Void) {
        var object = object
        edit(&object)
        if let data = try? JSONSerialization.data(withJSONObject: object, options: [.sortedKeys]) {
            json = String(decoding: data, as: UTF8.self)
        }
    }

    private static func models(in object: [String: Any]) -> [[String: Any]] {
        object["models"] as? [[String: Any]] ?? []
    }
}
