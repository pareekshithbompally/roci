import Client
import Observation
import SwiftUI

/// One stored setting as a pane edits it: loaded once, each change shown at once and saved (read-merge-write, so a
/// field another part of the app changed meanwhile is kept). Failures go to the pane's `SaveTracker`.
@Observable @MainActor
public final class StoredValue<Setting: StoredSetting> {
    public private(set) var value = Setting.defaults
    private let client: any BackendClient
    private let saving: SaveTracker

    public init(client: any BackendClient, saving: SaveTracker) {
        self.client = client
        self.saving = saving
    }

    public func load() async {
        value = await client.read(Setting.self)
    }

    /// Changes one field and saves it.
    public func set<Field: Sendable>(
        _ field: WritableKeyPath<Setting, Field> & Sendable, _ newValue: Field
    ) async {
        await change { $0[keyPath: field] = newValue }
    }

    /// Applies `change` and saves; the screen shows it before the write finishes.
    public func change(_ change: @escaping @Sendable (inout Setting) -> Void) async {
        change(&value)
        await saving.run { value = try await client.update(Setting.self, change) }
    }

    /// A control's binding to one field: shows the field, saves each change.
    public func binding<Field: Sendable>(_ field: WritableKeyPath<Setting, Field> & Sendable) -> Binding<Field> {
        Binding(
            get: { self.value[keyPath: field] },
            set: { newValue in Task { await self.set(field, newValue) } })
    }
}
