#if os(iOS)
    /// A menu's rows between two dividers, under their title when they have one: how iOS groups them.
    struct MenuGroup {
        var title: String?
        var entries: [MenuEntry] = []

        static func split(_ entries: [MenuEntry]) -> [MenuGroup] {
            var groups = [MenuGroup()]
            for entry in entries {
                switch entry {
                case .divider: groups.append(MenuGroup())
                case .section(let title): groups.append(MenuGroup(title: title))
                case .action, .toggle, .submenu, .facts: groups[groups.count - 1].entries.append(entry)
                }
            }
            return groups.filter { $0.title != nil || !$0.entries.isEmpty }
        }
    }
#endif
