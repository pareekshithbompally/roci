import Client
import Foundation
import FoundationModels

/// A JSON Schema (as the backend sends it) as FoundationModels' guided-generation schema: object, array, string,
/// number, integer, boolean and string enums.
enum OutputSchema {
    static func generationSchema(from json: String) throws -> GenerationSchema {
        guard let root = try JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: Any] else {
            throw OnDeviceModelError.failed("invalid output schema")
        }
        return try GenerationSchema(root: dynamicSchema(root, name: "Output"), dependencies: [])
    }

    private static func dynamicSchema(_ node: [String: Any], name: String) -> DynamicGenerationSchema {
        if let choices = node["enum"] as? [String] {
            return DynamicGenerationSchema(name: name, description: node["description"] as? String, anyOf: choices)
        }
        switch node["type"] as? String {
        case "object":
            let properties = node["properties"] as? [String: Any] ?? [:]
            let required = Set(node["required"] as? [String] ?? [])
            return DynamicGenerationSchema(
                name: name,
                description: node["description"] as? String,
                properties: properties.keys.sorted().map { key in
                    let child = properties[key] as? [String: Any] ?? [:]
                    return DynamicGenerationSchema.Property(
                        name: key,
                        description: child["description"] as? String,
                        schema: dynamicSchema(child, name: "\(name)_\(key)"),
                        isOptional: !required.contains(key))
                })
        case "array":
            return DynamicGenerationSchema(
                arrayOf: dynamicSchema(node["items"] as? [String: Any] ?? [:], name: "\(name)_item"))
        case "number": return DynamicGenerationSchema(type: Double.self)
        case "integer": return DynamicGenerationSchema(type: Int.self)
        case "boolean": return DynamicGenerationSchema(type: Bool.self)
        default: return DynamicGenerationSchema(type: String.self)
        }
    }
}
