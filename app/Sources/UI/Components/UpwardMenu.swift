import AppKit

/// A native menu of actions that opens above the view it belongs to, right-aligned: a corner button's menu stays in
/// the window (macOS otherwise drops menus downward).
@MainActor enum UpwardMenu {
    /// Opens `actions` above `view`, its icons drawn in the menu's text colour; returns once one is chosen or none is.
    static func open(_ actions: [PageAction], above view: NSView) {
        let target = MenuTarget(actions)
        let menu = NSMenu()
        for (index, action) in actions.enumerated() {
            let item = NSMenuItem(title: action.title, action: #selector(MenuTarget.run(_:)), keyEquivalent: "")
            item.target = target
            item.tag = index
            item.image = action.glyph?.menuImage
            // macOS 27 hides menu images unless asked; these are the items' identity (Ask is the app's mark).
            if #available(macOS 27, *) { item.preferredImageVisibility = .visible }
            menu.addItem(item)
        }
        let size = menu.size
        // The menu's top-left corner, so its bottom edge sits the small gap above the view, its right edge on the view's.
        let top = view.isFlipped ? -(Spacing.small + size.height) : view.bounds.maxY + Spacing.small + size.height
        withExtendedLifetime(target) {
            _ = menu.popUp(positioning: nil, at: NSPoint(x: view.bounds.maxX - size.width, y: top), in: view)
        }
    }
}

/// Runs the chosen menu item's action.
private final class MenuTarget: NSObject {
    private let actions: [PageAction]

    init(_ actions: [PageAction]) {
        self.actions = actions
    }

    @MainActor @objc func run(_ item: NSMenuItem) {
        actions[item.tag].action()
    }
}
