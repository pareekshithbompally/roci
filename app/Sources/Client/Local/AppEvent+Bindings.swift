import Bindings
import Foundation

extension AppEvent {
    init(_ value: ApiEvent) {
        switch value {
        case .core(let event): self.init(event)
        case .lagged(let missed): self = .lagged(missed: Int(missed))
        case .approvalRequested(let request): self = .approvalRequested(ApprovalRequest(request))
        case .mcpApprovalRequested(let request): self = .mcpApprovalRequested(McpApprovalRequest(request))
        case .calendarChanged: self = .calendarChanged
        case .meetingRecordRequested(let event, let join):
            self = .meetingRecordRequested(event: CalendarEvent(event), join: join)
        case .hexSyncChanged: self = .hexSyncChanged
        }
    }

    init(_ value: Event) {
        switch value {
        case .storeOpened: self = .storeOpened
        case .meetingUpdated(let id): self = .meetingUpdated(meetingId: id)
        case .meetingDeleted(let id): self = .meetingDeleted(meetingId: id)
        case .callDetected(let appName, let bundleId): self = .callDetected(appName: appName, bundleId: bundleId)
        case .chatSaved(let id): self = .chatSaved(sessionId: id)
        case .chatDeleted(let id): self = .chatDeleted(sessionId: id)
        case .fileAdded(let id): self = .fileAdded(assetId: id)
        case .indexProgressed(let done, let total): self = .indexProgressed(done: Int(done), total: Int(total))
        case .sourceIndexed(let kind, let id, let state):
            self = .sourceIndexed(ownerKind: kind, ownerId: id, state: state)
        case .indexRebuilt: self = .indexRebuilt
        case .modelDownloadProgressed(let id, let done, let total):
            self = .modelDownloadProgressed(modelId: id, downloadedBytes: Int(done), totalBytes: Int(total))
        case .modelDownloadFinished(let id, let error, let cancelled):
            self = .modelDownloadFinished(modelId: id, error: error, cancelled: cancelled)
        case .modelLoadChanged(let id, let loaded): self = .modelLoadChanged(modelId: id, loaded: loaded)
        case .modelLoadStarted(let id): self = .modelLoadStarted(modelId: id)
        case .modelFactsUpdated: self = .modelFactsUpdated
        case .recordingStarted(let id): self = .recordingStarted(meetingId: id)
        case .recordingStopped(let id): self = .recordingStopped(meetingId: id)
        case .recordingPauseChanged(let id, let paused): self = .recordingPauseChanged(meetingId: id, paused: paused)
        case .levelMeasured(let microphone, let system): self = .levelMeasured(microphone: microphone, system: system)
        case .inputDeviceChanged(let name): self = .inputDeviceChanged(name: name)
        case .levelFrameMeasured(let levels, let level, let peak):
            self = .levelFrameMeasured(levels: levels, level: level, peak: peak)
        case .callOfferWithdrawn(let bundleId): self = .callOfferWithdrawn(bundleId: bundleId)
        case .liveTextUpdated(let id, let committed, let tentative):
            self = .liveTextUpdated(meetingId: id, committed: committed, tentative: tentative)
        case .transcriptionProgressed(let id, let current, let total):
            self = .transcriptionProgressed(meetingId: id, current: Int(current), total: Int(total))
        case .dictationStateChanged(let id, let state, let startedAtMs):
            self = .dictationStateChanged(id: id, state: DictationState(state), startedAt: Date(unixMs: startedAtMs))
        case .dictationBandsMeasured(let id, let bands): self = .dictationBandsMeasured(id: id, bands: bands)
        case .dictationTextChanged(let id, let committed, let tentative):
            self = .dictationTextChanged(id: id, committed: committed, tentative: tentative)
        case .dictationLiveLost(let id): self = .dictationLiveLost(id: id)
        case .dictationEnded(let id, let ending, let text):
            self = .dictationEnded(id: id, ending: DictationEnding(ending), text: text)
        case .speechChunkStarted(let requestId, let index, let text):
            self = .speechChunkStarted(requestId: requestId, index: Int(index), text: text)
        case .speechFinished(let requestId): self = .speechFinished(requestId: requestId)
        case .hexMeetingFinished(let id): self = .hexMeetingFinished(hexMeetingId: id)
        case .hexWatchChanged(let state): self = .hexWatchChanged(state: HexWatchState(state))
        case .notificationAnswered(let id, let action, let userInfo):
            self = .notificationAnswered(noticeId: id, action: action, userInfo: userInfo)
        case .settingChanged(let key): self = .settingChanged(SettingKey(key))
        case .providersChanged(let provider): self = .providersChanged(provider: provider)
        case .permissionsChanged: self = .permissionsChanged
        case .mcpServerUpdated(let server): self = .mcpServerUpdated(server: server)
        case .mcpHostChanged: self = .mcpHostChanged
        }
    }
}
