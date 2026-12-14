import UI

extension PanelBarAction {
    /// Ask's New Chat, over its pane: the chat about the page started afresh.
    static func newChat(_ action: @escaping () -> Void) -> PanelBarAction {
        PanelBarAction("square.and.pencil", help: SharedCopy.newChat, action: action)
    }
}
