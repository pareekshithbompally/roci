#if os(iOS)
    import SwiftUI
    import UIKit

    extension UIMenu {
        /// `MenuEntry` rows as UIKit's menu, for text that opens one; everywhere else SwiftUI's shows them (`MenuButton`).
        convenience init(entries: [MenuEntry]) {
            self.init(
                children: MenuGroup.split(entries).map { group in
                    UIMenu(title: group.title ?? "", options: .displayInline, children: group.entries.map(\.element))
                })
        }
    }

    extension MenuEntry {
        @MainActor fileprivate var element: UIMenuElement {
            switch self {
            case .action(let title, let detail, let icon, let isChosen, let run):
                UIAction(title: title, subtitle: detail, image: icon?.image, state: isChosen ? .on : .off) { _ in run()
                }
            case .toggle(let title, let detail, let icon, let isOn, let isEnabled, let set):
                UIAction(
                    title: title, subtitle: detail, image: icon?.image, attributes: isEnabled ? [] : .disabled,
                    state: isOn ? .on : .off
                ) { _ in set(!isOn) }
            case .submenu(let title, let detail, let icon, let entries):
                UIMenu(title: title, subtitle: detail, image: icon?.image, children: UIMenu(entries: entries).children)
            case .facts(let sections):
                UIMenu(
                    options: .displayInline,
                    children: sections.flatMap(\.facts).map { fact in
                        UIAction(title: fact.label, subtitle: fact.value, attributes: .disabled) { _ in }
                    })
            // `MenuGroup` has taken these out.
            case .section, .divider: UIMenu(options: .displayInline)
            }
        }
    }

    extension MenuIcon {
        fileprivate var image: UIImage? {
            switch self {
            case .symbol(let name): UIImage(systemName: name)
            case .image(let image): image
            }
        }
    }
#endif
