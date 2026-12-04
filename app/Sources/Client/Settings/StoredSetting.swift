import Foundation

/// A setting stored as one JSON value, with the old app's defaults for anything missing (a value saved by an older
/// version, or none yet). Reading never fails; writing replaces the whole value.
public protocol StoredSetting: Codable, Sendable, Equatable {
    static var key: SettingKey { get }
    static var defaults: Self { get }
}

extension BackendClient {
    /// The setting, or its defaults when unset or unreadable.
    public func read<S: StoredSetting>(_ setting: S.Type) async -> S {
        (try? await readSetting(S.key, as: S.self)) ?? S.defaults
    }

    /// Reads the setting, applies `change` and saves the result; returns what was saved.
    @discardableResult
    public func update<S: StoredSetting>(_ setting: S.Type, _ change: (inout S) -> Void) async throws -> S {
        var value = await read(S.self)
        change(&value)
        try await writeSetting(S.key, value)
        return value
    }
}

extension KeyedDecodingContainer {
    /// The value at `key`, or `fallback` when it is missing or another shape: stored settings decode whatever an
    /// older version saved.
    public func value<T: Decodable>(_ key: Key, or fallback: @autoclosure () -> T) -> T {
        ((try? decodeIfPresent(T.self, forKey: key)) ?? nil) ?? fallback()
    }
}
