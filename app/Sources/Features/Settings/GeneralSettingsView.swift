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
                        "Tool Activity shows the tools used in each answer. Model Icons shows a local model’s maker in model menus."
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
                        String(localized: "Refine results"), isOn: .saving(model.refineSearch, model.setRefineSearch)
                    )
                    .settingsSwitch()
                    .disabled(!onDevice.hasSearchModels)
                }
            }
        }
        .task { await model.load() }
    }
}
