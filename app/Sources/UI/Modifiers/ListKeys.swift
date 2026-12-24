import SwiftUI

extension View {
    /// A list's keys: the arrows along `axis` move the selection, the other two `across` a grid's rows; Return, Space and Delete act on the selected row, where the list has them.
    public func listKeys<Item>(
        _ selected: Item?, along axis: Axis = .vertical, move: @escaping (Int) -> Void,
        across: ((Int) -> Void)? = nil, open: @escaping (Item) -> Void,
        space: ((Item) -> Void)? = nil, delete: ((Item) -> Void)? = nil
    ) -> some View {
        func act(_ action: ((Item) -> Void)?) -> KeyPress.Result {
            guard let selected, let action else { return .ignored }
            action(selected)
            return .handled
        }
        func step(_ move: ((Int) -> Void)?, _ by: Int) -> KeyPress.Result {
            guard let move else { return .ignored }
            move(by)
            return .handled
        }
        let vertical = axis == .vertical ? move : across
        let horizontal = axis == .vertical ? across : move
        return
            focusable()
            .focusEffectDisabled()
            .onKeyPress(.upArrow) { step(vertical, -1) }
            .onKeyPress(.downArrow) { step(vertical, 1) }
            .onKeyPress(.leftArrow) { step(horizontal, -1) }
            .onKeyPress(.rightArrow) { step(horizontal, 1) }
            .onKeyPress(.return) { act(open) }
            .onKeyPress(.space) { act(space) }
            .onKeyPress(.delete) { act(delete) }
    }
}
