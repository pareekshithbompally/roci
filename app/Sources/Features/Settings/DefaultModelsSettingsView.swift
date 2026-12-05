import Client
import SwiftUI
import UI

/// Settings › Default Models.
struct DefaultModelsSettingsView: View {
    @Bindable var model: DefaultModelsViewModel
    let header: PaneHeader

    var body: some View {
        SettingsPage(header: header, failure: model.saving.failure, isLoading: !model.saving.isLoaded) {
            SettingsSection(String(localized: "Chat")) {
                SettingsRow(String(localized: "Chat Model")) {
                    Picker("Chat Model", selection: .saving(model.chatModel, model.setChatModel)) {
                        Text("None").tag("")
                        ForEach(model.chatChoices, id: \.value) { Text($0.label).tag($0.value) }
                    }
                    .settingsMenu()
                }
                SettingsRow(String(localized: "Name Chats Automatically")) {
                    Toggle("Titles", isOn: .saving(model.titles, model.setTitles)).settingsSwitch()
                }
                SettingsRow(String(localized: "Suggest Follow-ups")) {
                    Toggle("Follow-ups", isOn: .saving(model.followUps, model.setFollowUps)).settingsSwitch()
                }
            }
            SettingsSection(
                String(localized: "Meetings"),
                footer: String(localized: "Summaries use the chat model unless you choose another.")
            ) {
                SettingsRow(String(localized: "Speech Recognition")) {
                    Picker("Speech Recognition", selection: .saving(model.speech, model.setSpeech)) {
                        Text("None").tag(DefaultModelsViewModel.SpeechKey?.none)
                        ForEach(model.speechChoices, id: \.self) { option in
                            Text(option.label + (option.live ? " · Live" : ""))
                                .tag(
                                    DefaultModelsViewModel.SpeechKey?.some(
                                        .init(provider: option.provider, model: option.model)))
                        }
                    }
                    .settingsMenu()
                }
                SettingsRow(String(localized: "Summaries")) {
                    Picker("Summaries", selection: .saving(model.summaryModel, model.setSummaryModel)) {
                        Text("Same as Chat").tag("")
                        ForEach(model.chatChoices, id: \.value) { Text($0.label).tag($0.value) }
                    }
                    .settingsMenu()
                }
            }
            SettingsSection(String(localized: "Images")) {
                SettingsRow(String(localized: "Image Generation")) {
                    Picker("Image Generation", selection: .saving(model.image, model.setImage)) {
                        Text("Off").tag(DefaultModelsViewModel.SpeechKey?.none)
                        ForEach(model.imageChoices, id: \.value) { choice in
                            Text(choice.label)
                                .tag(
                                    DefaultModelsViewModel.SpeechKey?.some(
                                        .init(provider: choice.provider, model: choice.modelId)))
                        }
                    }
                    .settingsMenu()
                }
            }
        }
        .task { await model.load() }
    }
}
