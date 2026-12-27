import ActivityKit
import AppIntents
import Client
import SwiftUI
import UI
import WidgetKit

/// Dictation outside the app: its Live Activity, and its button for Control Center and the Lock Screen.
@main
struct DictationWidgets: WidgetBundle {
    var body: some Widget {
        DictationLiveActivity()
        DictationControl()
    }
}

struct DictationControl: ControlWidget {
    var body: some ControlWidgetConfiguration {
        StaticControlConfiguration(kind: "dictate") {
            ControlWidgetButton(action: DictateIntent()) { Label("Dictate", systemImage: "mic") }
        }
        .displayName("Dictate")
    }
}

struct DictationLiveActivity: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: DictationAttributes.self) { context in
            HStack(spacing: Spacing.medium) {
                AppMark(size: IconSize.large)
                StageLabel(activity: context.state)
                Spacer()
                StopButton(activity: context.state)
            }
            .padding(Spacing.large)
        } dynamicIsland: { context in
            DynamicIsland {
                DynamicIslandExpandedRegion(.leading) { AppMark(size: IconSize.large) }
                DynamicIslandExpandedRegion(.center) { StageLabel(activity: context.state) }
                DynamicIslandExpandedRegion(.trailing) { StopButton(activity: context.state) }
            } compactLeading: {
                AppMark(size: IconSize.small)
            } compactTrailing: {
                StageSymbol(stage: context.state.stage)
            } minimal: {
                StageSymbol(stage: context.state.stage)
            }
        }
    }
}

private struct StageLabel: View {
    let activity: PhoneSpeechActivity

    var body: some View {
        VStack(alignment: .leading, spacing: Spacing.hairline) {
            switch activity.stage {
            case .starting:
                Text("Starting").font(Typography.section)
            case .listening:
                Text("Listening").font(Typography.section)
                Text(activity.at, style: .timer).font(Typography.figure).foregroundStyle(Palette.secondaryText)
            case .transcribing:
                Text("Transcribing").font(Typography.section)
            case .micOpen:
                Text("Microphone On").font(Typography.section)
                Text("Until \(activity.at, style: .time)")
                    .font(Typography.callout)
                    .foregroundStyle(Palette.secondaryText)
            }
        }
    }
}

private struct StageSymbol: View {
    let stage: PhoneSpeechActivity.Stage

    var body: some View {
        Image(systemName: stage == .micOpen ? "mic.fill" : "waveform").foregroundStyle(Palette.accent)
    }
}

/// Ends the dictation, or closes the open microphone.
private struct StopButton: View {
    let activity: PhoneSpeechActivity

    var body: some View {
        switch activity.stage {
        case .listening:
            Button(intent: DictateIntent()) { Label("Done", systemImage: "checkmark") }
                .tint(Palette.mainAction)
        case .starting, .transcribing: EmptyView()
        case .micOpen: Button("Turn Off", intent: CloseMicrophoneIntent())
        }
    }
}
