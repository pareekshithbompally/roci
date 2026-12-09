import Client
import SwiftUI
import UI

/// A to-do list's keys: ↑↓ move, Space ticks, Return shows its details, Delete asks first.
struct TodoKeys: ViewModifier {
    let model: TodosViewModel

    func body(content: Content) -> some View {
        content
            .focusable()
            .focusEffectDisabled()
            .onKeyPress(.upArrow) {
                model.move(-1); return .handled
            }
            .onKeyPress(.downArrow) {
                model.move(1); return .handled
            }
            .onKeyPress(.return) {
                model.toggleSelectedDetails(); return .handled
            }
            .onKeyPress(.space) {
                guard let selected = model.selected else { return .ignored }
                Task { await model.setDone(selected, !selected.completed) }
                return .handled
            }
            .onKeyPress(.delete) {
                guard let selected = model.selected else { return .ignored }
                model.deleting = selected
                return .handled
            }
    }
}
