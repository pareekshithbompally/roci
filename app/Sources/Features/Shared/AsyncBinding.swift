import SwiftUI

extension Binding where Value: Sendable {
    /// A binding that shows `value` and hands each change to `save`, which updates the view model and writes it.
    @MainActor
    static func saving(_ value: Value, _ save: @escaping @MainActor (Value) async -> Void) -> Binding<Value> {
        Binding(get: { value }, set: { new in Task { @MainActor in await save(new) } })
    }
}
