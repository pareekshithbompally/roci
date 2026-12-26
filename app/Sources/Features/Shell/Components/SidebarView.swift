#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// The sidebar: the mark and Search above the destinations and Recents, or in Settings the way back above its panes.
    struct SidebarView: View {
        @Bindable var model: ShellViewModel
        let onRename: (SessionItem) -> Void
        let onDelete: (SessionItem) -> Void

        var body: some View {
            Group {
                if let settings = model.settings {
                    PinnedScrollColumn {
                        shortcutRow(String(localized: "Back to App"), systemImage: "chevron.left", .leaveSettings) {
                            model.closeSettings()
                        }
                        .keyboardShortcut(AppShortcut.leaveSettings.keyboardShortcut)
                        .padding(.bottom, Spacing.medium)
                    } content: {
                        SettingsSidebarView(model: settings)
                    }
                } else {
                    PinnedScrollColumn(paging: paging) {
                        markRow
                        shortcutRow(String(localized: "Search"), systemImage: "magnifyingglass", .search) {
                            model.showSearch()
                        }
                    } content: {
                        destinations
                        recents
                    } footer: {
                        HStack(spacing: Spacing.xSmall) {
                            button(Row(String(localized: "Settings"), systemImage: "gearshape")) {
                                model.openSettings()
                            }
                            ActivityTray(shell: model)
                        }
                        .padding(.vertical, Spacing.small)
                        .motion(Motion.quick, value: model.activity.view.lead == nil)
                    }
                }
            }
            .padding(.horizontal, Spacing.small)
            .background(Palette.sidebar)
        }

        /// The app's mark and name; a new chat, as the pen is.
        private var markRow: some View {
            button(Row(model.appName, glyph: .mark).fontWeight(Typography.strongWeight)) { model.newChat() }
                .accessibilityLabel(Text("New chat in \(model.appName)"))
        }

        @ViewBuilder private var destinations: some View {
            agenda
            destination(.routines, RoutinesCopy.title, RoutinesCopy.symbol)
            destination(.knowledge, KnowledgeCopy.title, SessionSymbol.knowledge)
            destination(.library, String(localized: "Gallery"), "photo.on.rectangle")
            destination(.dictations, String(localized: "Dictations"), "mic")
        }

        /// Agenda: To-dos, Calendar and People under one row, opening the tab shown last; its count is what needs the user.
        private var agenda: some View {
            let count = model.overview.needsYou
            return button(
                Row(AgendaCopy.title, systemImage: AgendaCopy.symbol, isSelected: model.destination?.isAgenda == true) {
                    if count > 0 {
                        Text(count, format: .number).font(Typography.figure).foregroundStyle(Palette.secondaryText)
                    }
                }
            ) { model.openAgenda() }
            .accessibilityValue(count > 0 ? AgendaCopy.needCount(count) : "")
        }

        @ViewBuilder private var recents: some View {
            SidebarSectionLabel(String(localized: "Recents"))
            let none = ListNote(String(localized: "No recordings or chats yet"))
            PhasedList(model.historyPhase, empty: none, noMatch: none) {
                ForEach(model.history) { item in
                    button(HistoryRow(item: item, isSelected: model.isOpen(item))) { model.open(destination(of: item)) }
                        .contextMenu { SessionActions(item: item, onRename: onRename, onDelete: onDelete) }
                }
            }
        }

        /// Recents load page by page as they scroll.
        private var paging: Paging { model.historyPaging }

        private func destination(_ destination: Destination, _ title: String, _ icon: String) -> some View {
            button(Row(title, systemImage: icon, isSelected: model.destination?.section == destination)) {
                model.open(destination)
            }
        }

        /// A row with its shortcut's keys at the end.
        private func shortcutRow(
            _ title: String, systemImage: String, _ shortcut: AppShortcut, action: @escaping () -> Void
        ) -> some View {
            button(Row(title, systemImage: systemImage) { KeyCaps(shortcut.keyCaps) }, action: action)
        }

        private func button(_ label: some View, action: @escaping () -> Void) -> some View {
            Button(action: action) { label }.buttonStyle(.plain)
        }

        private func destination(of item: SessionItem) -> Destination {
            switch item {
            case .meeting(let meeting): .meeting(id: meeting.id)
            case .chat(let chat): .chat(id: chat.id)
            }
        }
    }
#endif
