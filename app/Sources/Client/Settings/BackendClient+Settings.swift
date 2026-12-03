import Foundation

extension BackendClient {
    /// The setting decoded as `T`; nil when unset or not in that shape.
    public func readSetting<T: Decodable>(_ key: SettingKey, as type: T.Type = T.self) async throws -> T? {
        guard let text = try await getSetting(key.rawValue) else { return nil }
        return try? JSONDecoder().decode(T.self, from: Data(text.utf8))
    }

    /// Saves `value` as the setting's JSON.
    public func writeSetting<T: Encodable>(_ key: SettingKey, _ value: T) async throws {
        let data = try JSONEncoder().encode(value)
        try await setSetting(key.rawValue, value: String(decoding: data, as: UTF8.self))
    }

    /// Whether the integration's switch is on.
    public func isIntegrationOn(_ key: SettingKey) async -> Bool {
        (try? await readSetting(key, as: IntegrationSetting.self))?.enabled ?? false
    }
}
