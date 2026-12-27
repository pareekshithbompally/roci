#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// Settings › General.
    struct GeneralSettingsView: View {
        @Bindable var model: GeneralSettingsViewModel
        /// Whether search's models are downloaded: Refine results needs the reranker.
        let onDevice: OnDeviceViewModel
        let header: PaneHeader
        @AppStorage(Appearance.storageKey) private var appearance = Appearance.system
        @AppStorage(MenuBarItem.storageKey) private var showsMenuBarItem = true

        var body: some View {
            SettingsPage(header: header, failure: model.saving.failure, isLoading: !model.saving.isLoaded) {
                SettingsSection(
                    String(localized: "Appearance"),
                    footer: String(
                        localized:
                            "Tool Activity shows the tools used in each answer. Model Icons shows a local model’s maker in model menus. Suggestions are the cards on the new chat page, such as your next meeting."
                    )
                ) {
                    SettingsRow(String(localized: "Theme")) {
                        SegmentedChoice(
                            String(localized: "Theme"), selection: $appearance,
                            options: Appearance.allCases.map { ($0, $0.title) })
                    }
                    SettingsRow(String(localized: "Menu Bar")) {
                        Toggle("Show in menu bar", isOn: $showsMenuBarItem).settingsSwitch()
                    }
                    SettingsRow(String(localized: "Suggestions")) {
                        Toggle("Show suggestions", isOn: .saving(model.showStartCards, model.setShowStartCards))
                            .settingsSwitch()
                    }
                    SettingsRow(String(localized: "Model Icons")) {
                        Toggle("Show model icons", isOn: .saving(model.showModelIcons, model.setShowModelIcons))
                            .settingsSwitch()
                    }
                    SettingsRow(String(localized: "Tool Activity")) {
                        Toggle("Show tool activity", isOn: .saving(model.showToolActivity, model.setShowToolActivity))
                            .settingsSwitch()
                    }
                }
                SettingsSection(
                    String(localized: "Search"),
                    footer: String(
                        localized:
                            "Runs one more model on each document search, so the passage that answers comes first more often; each search takes a second or two longer. Needs the search models from Default Models."
                    )
                ) {
                    SettingsRow(String(localized: "Refine results")) {
                        Toggle(
                            String(localized: "Refine results"),
                            isOn: .saving(model.refineSearch, model.setRefineSearch)
                        )
                        .settingsSwitch()
                        .disabled(!onDevice.hasSearchModels)
                    }
                }
                routines
            }
            .task { await model.load() }
        }

        private var routines: some View {
            let limits = model.routines
            return SettingsSection(
                RoutinesCopy.title,
                footer: String(
                    localized:
                        "Routines run while Roci is open and your Mac is awake. Models without a known price don’t count toward the spending limit."
                )
            ) {
                SettingsRow(String(localized: "Open at login")) {
                    Toggle("Open at login", isOn: .saving(model.opensAtLogin, model.setOpensAtLogin)).settingsSwitch()
                }
                limit(
                    String(localized: "Max cloud spending a day"), limits.dailyCost, of: limits.dailyCostOptions,
                    change: { .setDailyCost($0) }
                ) { $0.formatted(.currency(code: "USD").precision(.fractionLength(0))) }
                limit(
                    String(localized: "Max time per run"), limits.maxMinutes, of: limits.minuteOptions,
                    change: { .setMaxMinutes($0) }
                ) { String(localized: "\($0) minutes") }
                limit(
                    String(localized: "Max tool calls per run"), limits.maxToolCalls, of: limits.toolCallOptions,
                    change: { .setMaxToolCalls($0) }
                ) { $0.formatted() }
            }
        }

        /// One limit's row: Rust's choices, worded by `words`.
        private func limit(
            _ title: String, _ value: Int, of options: [Int], change: @escaping (Int) -> RoutineSettingsChange,
            words: @escaping (Int) -> String
        ) -> some View {
            SettingsMenuRow(title, value, options, label: words) { await model.setRoutineLimit(change($0)) }
        }
    }
#endif
