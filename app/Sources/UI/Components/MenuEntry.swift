/// One entry of a `MenuButton`'s menu.
public enum MenuEntry {
    /// A row that does something and closes the menu.
    case action(
        _ title: String, detail: String? = nil, icon: MenuIcon? = nil, isChosen: Bool = false,
        run: @MainActor () -> Void)
    /// A row with a switch: flipping it keeps the menu open.
    case toggle(
        _ title: String, detail: String? = nil, icon: MenuIcon? = nil, isOn: Bool, isEnabled: Bool = true,
        set: @MainActor (Bool) -> Void)
    /// A row that opens more beside it.
    case submenu(_ title: String, detail: String? = nil, icon: MenuIcon? = nil, entries: [MenuEntry])
    /// A title over the rows that follow.
    case section(_ title: String)
    /// Read-only figures, drawn as a facts popover draws them (a submenu's whole content).
    case facts([FactSection])
    case divider
}
