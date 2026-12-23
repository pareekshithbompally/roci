import SwiftUI

extension View {
    /// A list's keys: the arrows move the selection; Return, Space and Delete act on the selected row, where the list has them.
    public func listKeys<Item>(
        _ selected: Item?, along axis: Axis = .vertical, move: @escaping (Int) -> Void, open: @escaping (Item) -> Void,
        space: ((Item) -> Void)? = nil, delete: ((Item) -> Void)? = nil
    ) -> some View {
        func act(_ action: ((Item) -> Void)?) -> KeyPress.Result {
            guard let selected, let action else { return .ignored }
            action(selected)
            return .handled
        }
        return
            focusable()
            .focusEffectDisabled()
            .onKeyPress(axis == .vertical ? .upArrow : .leftArrow) {
                move(-1)
                return .handled
            }
            .onKeyPress(axis == .vertical ? .downArrow : .rightArrow) {
                move(1)
                return .handled
            }
            .onKeyPress(.return) { act(open) }
            .onKeyPress(.space) { act(space) }
            .onKeyPress(.delete) { act(delete) }
    }
}
