import Client
import Foundation
import UI

/// How a live task reads in the popover and menu bar: its name, step, detail line and buttons; Rust decides the state.
extension ActivityItem {
    /// Its title, or what it is when it has none (the index).
    public var name: String {
        if !title.isEmpty { return title }
        return kind == .indexing ? String(localized: "Search index") : String(localized: "Untitled")
    }

    /// The step it is at: "Transcribing", "Downloaded", "Couldn't download".
    public var stageLabel: String {
        switch status {
        case .failed: failedLabel
        case .cancelled: String(localized: "Cancelled")
        case .complete: completeLabel
        case .waiting: String(localized: "Waiting")
        case .active: activeLabel
        }
    }

    /// The detail line after the step: "2/4 · 40%", "612 MB of 1.5 GB · 41%", or why it failed.
    public var detailParts: [String] {
        if status == .failed { return failure.map { [$0] } ?? [] }
        var parts: [String] = []
        if let bytes {
            parts.append(
                String(
                    localized:
                        "\(Int64(bytes.done).formatted(.byteCount(style: .file))) of \(Int64(bytes.total).formatted(.byteCount(style: .file)))"
                ))
        } else if let step, kind != .indexing || step.total > 0 {
            parts.append("\(step.done.formatted())/\(step.total.formatted())")
        }
        if let fraction { parts.append(fraction.formatted(.percent)) }
        return parts
    }

    /// How far it is, for the bar; nil while not running or not measured.
    public var fraction: Double? { percent.map { Double($0) / 100 } }

    /// The task's mark, in its row and on the activity button; a meeting's steps take their phase's own.
    @MainActor var mark: ActivityMark {
        switch status {
        case .failed: ActivityMark("exclamationmark.circle.fill", tint: Palette.failure)
        case .complete, .cancelled: ActivityMark("checkmark.circle.fill", tint: Palette.success)
        case .waiting: ActivityMark("circle.dashed", tint: Palette.tertiaryText)
        case .active: activeMark
        }
    }

    @MainActor private var activeMark: ActivityMark {
        switch stage {
        case .recording: phaseMark(.recording)
        case .paused: ActivityMark("pause.circle.fill", tint: Palette.secondaryText)
        case .transcribing: phaseMark(.transcribing)
        case .summarizing: phaseMark(.summarizing)
        case .importing: ActivityMark("square.and.arrow.down", tint: Palette.primaryText, activity: .pulse)
        case .downloading: ActivityMark("arrow.down.circle", tint: Palette.primaryText, activity: .pulse)
        case .indexing: ActivityMark("doc.text.magnifyingglass", tint: Palette.primaryText, activity: .pulse)
        case .running: ActivityMark(RoutinesCopy.symbol, tint: Palette.primaryText, activity: .pulse)
        }
    }

    @MainActor private func phaseMark(_ phase: MeetingPhase) -> ActivityMark {
        ActivityMark(phase.systemImage, tint: phase.tint, activity: phase.activity)
    }

    /// A button's symbol, words and tone.
    public static func button(_ action: ActivityAction) -> (systemImage: String, help: String, tone: IconButton.Tone) {
        switch action {
        case .pause: ("pause.fill", String(localized: "Pause"), .neutral)
        case .resume: ("play.fill", String(localized: "Resume"), .neutral)
        case .stop: ("stop.fill", String(localized: "Stop"), .neutral)
        case .cancel: ("xmark", String(localized: "Cancel"), .neutral)
        case .retry: ("arrow.clockwise", String(localized: "Try Again"), .neutral)
        case .open: ("arrow.up.forward.square", String(localized: "Open"), .neutral)
        }
    }

    private var activeLabel: String {
        switch stage {
        case .recording: String(localized: "Recording")
        case .paused: String(localized: "Paused")
        case .transcribing: String(localized: "Transcribing")
        case .summarizing: String(localized: "Summarizing")
        case .importing: String(localized: "Importing")
        case .downloading: String(localized: "Downloading")
        case .indexing: String(localized: "Indexing")
        case .running: String(localized: "Running")
        }
    }

    private var completeLabel: String {
        switch kind {
        case .download: String(localized: "Downloaded")
        case .import: String(localized: "Imported")
        default: String(localized: "Ready")
        }
    }

    private var failedLabel: String {
        switch kind {
        case .recording: String(localized: "Couldn't record")
        case .processing:
            stage == .summarizing ? String(localized: "Couldn't summarize") : String(localized: "Couldn't transcribe")
        case .import: String(localized: "Couldn't import")
        case .download: String(localized: "Couldn't download")
        case .indexing: String(localized: "Couldn't index")
        case .routine: String(localized: "Couldn't finish")
        }
    }
}

extension ActivitySummary {
    /// The button's label: one task by name and percent, several by count.
    public func label(_ items: [ActivityItem]) -> String {
        if count == 1, let item = items.first {
            return item.fraction.map { item.name + MenuOption.factSeparator + $0.formatted(.percent) } ?? item.name
        }
        return heading
    }

    /// The popover's heading, as the old tray's: "1 task", "3 tasks".
    public var heading: String {
        String(AttributedString(localized: "^[\(count) task](inflect: true)").characters)
    }
}

extension ActivityView {
    /// The task the button stands for, in Rust's order: the first at work, one waiting, one failed, else the first.
    /// A live recording isn't one: its row in Recents and its dock show it.
    var lead: ActivityItem? {
        let work = items.filter { $0.kind != .recording || $0.status.isSettled }
        return work.first { $0.status == .active } ?? work.first { !$0.status.isSettled }
            ?? work.first { $0.status == .failed } ?? work.first
    }
}
