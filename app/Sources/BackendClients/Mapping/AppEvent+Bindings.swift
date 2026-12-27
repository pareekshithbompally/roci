import Bindings
import Client
import Foundation

extension AppEvent {
    init(_ value: ApiEvent) {
        switch value {
        case .core(let event): self.init(event)
        case .lagged(let missed): self = .lagged(missed: Int(missed))
        case .calendarChanged: self = .calendarChanged
        case .meetingRecordRequested(let event, let join):
            self = .meetingRecordRequested(event: CalendarEvent(event), join: join)
        case .callRecordRequested(let title): self = .callRecordRequested(title: title)
        case .recordingCheck(let id, let asking): self = .recordingCheck(meetingId: id, asking: asking.map(Int.init))
        case .hexSyncChanged: self = .hexSyncChanged
        case .activityChanged: self = .activityChanged
        }
    }

    init(_ value: Event) {
        switch value {
        case .storeOpened: self = .storeOpened
        case .meetingUpdated(let id): self = .meetingUpdated(meetingId: id)
        case .meetingDeleted(let id): self = .meetingDeleted(meetingId: id)
        case .callDetected(let appName, let bundleId): self = .callDetected(appName: appName, bundleId: bundleId)
        case .todosChanged(let ids): self = .todosChanged(todoIds: ids)
        case .entitiesChanged: self = .entitiesChanged
        case .skillsChanged: self = .skillsChanged
        case .routinesChanged: self = .routinesChanged
        case .runChanged(let id, let routine): self = .runChanged(runId: id, routineId: routine)
        case .summaryReady(let id): self = .summaryReady(meetingId: id)
        case .chatSaved(let id): self = .chatSaved(sessionId: id)
        case .replyStarted(let id): self = .replyStarted(sessionId: id)
        case .chatDeleted(let id): self = .chatDeleted(sessionId: id)
        case .dictationSaved(let id): self = .dictationSaved(id: id)
        case .dictationDeleted(let id): self = .dictationDeleted(id: id)
        case .fileAdded(let id): self = .fileAdded(assetId: id)
        case .fileMarked(let id): self = .fileMarked(assetId: id)
        case .assetsChanged(let kind): self = .assetsChanged(kind: kind)
        case .indexProgressed(let done, let total): self = .indexProgressed(done: Int(done), total: Int(total))
        case .sourceProgressed(let kind, let id, let done, let total):
            self = .sourceProgressed(ownerKind: kind, ownerId: id, done: Int(done), total: Int(total))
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
        case .recordingSourceChanged(let id, let source, let state):
            self = .recordingSourceChanged(meetingId: id, source: MeetingSource(source), state: CaptureState(state))
        case .levelFrameMeasured(let levels, let level, let peak, let speaking):
            self = .levelFrameMeasured(levels: levels, level: level, peak: peak, speaking: speaking)
        case .callOfferWithdrawn(let bundleId): self = .callOfferWithdrawn(bundleId: bundleId)
        case .liveTextUpdated(let id, let committed, let tentative):
            self = .liveTextUpdated(meetingId: id, committed: committed, tentative: tentative)
        case .transcriptionProgressed(let id, let current, let total):
            self = .transcriptionProgressed(meetingId: id, current: Int(current), total: Int(total))
        case .dictationStateChanged(let id, let state, let changedAt):
            self = .dictationStateChanged(id: id, state: DictationState(state), changedAt: Date(unixMs: changedAt))
        case .dictationTextChanged(let id, let committed, let tentative):
            self = .dictationTextChanged(id: id, committed: committed, tentative: tentative)
        case .dictationLiveLost(let id): self = .dictationLiveLost(id: id)
        case .dictationTakenOver(let id, let isMidway): self = .dictationTakenOver(id: id, isMidway: isMidway)
        case .dictationEnded(let id, let ending, let failure, let text):
            self = .dictationEnded(
                id: id, ending: DictationEnding(ending), failure: failure.map(DictationFailure.init), text: text)
        case .speechChunkStarted(let requestId, let index, let text):
            self = .speechChunkStarted(requestId: requestId, index: Int(index), text: text)
        case .speechMarkStarted(let requestId, let chunk, let mark):
            self = .speechMarkStarted(requestId: requestId, chunk: Int(chunk), mark: SpeechMark(mark))
        case .speechVoiceChanged(let requestId): self = .speechVoiceChanged(requestId: requestId)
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
