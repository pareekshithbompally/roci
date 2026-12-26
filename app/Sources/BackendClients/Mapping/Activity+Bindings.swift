import Bindings
import Client
import Foundation

extension ActivityItem {
    init(_ value: Bindings.ActivityItem) {
        self.init(
            id: value.id, subjectId: value.subjectId, kind: ActivityKind(value.kind),
            status: ActivityStatus(value.status),
            stage: ActivityStage(value.stage), title: value.title, step: value.step.map(ActivityCount.init),
            bytes: value.bytes.map(ActivityCount.init), percent: value.percent.map(Int.init), failure: value.failure,
            actions: value.actions.map(ActivityAction.init))
    }
}

extension ActivityView {
    init(_ value: Bindings.ActivityView) {
        self.init(items: value.items.map(ActivityItem.init), summary: ActivitySummary(value.summary))
    }
}

extension ActivitySummary {
    init(_ value: Bindings.ActivitySummary) {
        self.init(count: Int(value.count), running: value.running, failed: value.failed)
    }
}

extension ActivityCount {
    init(_ value: Bindings.ActivityCount) {
        self.init(done: Int(value.done), total: Int(value.total))
    }
}

extension ActivityKind {
    init(_ value: Bindings.ActivityKind) {
        switch value {
        case .recording: self = .recording
        case .processing: self = .processing
        case .import: self = .import
        case .download: self = .download
        case .indexing: self = .indexing
        case .routine: self = .routine
        }
    }
}

extension ActivityStatus {
    init(_ value: Bindings.ActivityStatus) {
        switch value {
        case .active: self = .active
        case .waiting: self = .waiting
        case .failed: self = .failed
        case .complete: self = .complete
        case .cancelled: self = .cancelled
        }
    }
}

extension ActivityStage {
    init(_ value: Bindings.ActivityStage) {
        switch value {
        case .recording: self = .recording
        case .paused: self = .paused
        case .transcribing: self = .transcribing
        case .summarizing: self = .summarizing
        case .importing: self = .importing
        case .downloading: self = .downloading
        case .indexing: self = .indexing
        case .running: self = .running
        }
    }
}

extension ActivityAction {
    init(_ value: Bindings.ActivityAction) {
        switch value {
        case .pause: self = .pause
        case .resume: self = .resume
        case .stop: self = .stop
        case .cancel: self = .cancel
        case .retry: self = .retry
        case .open: self = .open
        }
    }
}
