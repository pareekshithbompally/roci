import Foundation

/// What the backend announces. Most cases mean "re-read this"; the views refresh what they show.
public enum AppEvent: Sendable, Hashable {
    /// The subscriber fell behind and `missed` events were dropped: re-read everything on screen.
    case lagged(missed: Int)
    case calendarChanged
    /// A meeting reminder's Record or Join & record was pressed.
    case meetingRecordRequested(event: CalendarEvent, join: Bool)
    /// A detected call's Record was pressed and no calendar meeting matches it: record it under `title`.
    case callRecordRequested(title: String)
    /// The recording check asked on the meeting's page (notifications off): `asking` minutes heard nothing, or nil.
    case recordingCheck(meetingId: String, asking: Int?)
    /// The Hex row's state changed: read `getHexSync` again.
    case hexSyncChanged
    /// The live work changed: read `getActivity` again.
    case activityChanged

    case storeOpened
    case meetingUpdated(meetingId: String)
    case meetingDeleted(meetingId: String)
    case callDetected(appName: String, bundleId: String)
    /// To-dos were added, changed or deleted (any source): read them again.
    case todosChanged(todoIds: [String])
    /// People, organizations, projects or the memories about them changed other than with a meeting: read them again.
    case entitiesChanged
    /// Skills were added, changed or deleted: read them again.
    case skillsChanged
    /// Routines were added, changed or deleted: read them again.
    case routinesChanged
    /// A routine's run was queued, moved on or ended: read it again.
    case runChanged(runId: String, routineId: String)
    case summaryReady(meetingId: String)
    case callOfferWithdrawn(bundleId: String)
    case chatSaved(sessionId: String)
    /// A reply to a question typed in the chat began: whoever shows the chat can join it.
    case replyStarted(sessionId: String)
    case chatDeleted(sessionId: String)
    /// A dictation was kept for the Dictations list.
    case dictationSaved(id: String)
    case dictationDeleted(id: String)
    case fileAdded(assetId: String)
    /// A kept PDF was marked up.
    case fileMarked(assetId: String)
    /// A kept file of `kind` (image, speech, file …) was added or deleted.
    case assetsChanged(kind: String)
    case indexProgressed(done: Int, total: Int)
    /// One source's passages came on: `done` of `total`.
    case sourceProgressed(ownerKind: String, ownerId: String, done: Int, total: Int)
    case sourceIndexed(ownerKind: String, ownerId: String, state: String)
    case indexRebuilt
    case modelDownloadProgressed(modelId: String, downloadedBytes: Int, totalBytes: Int)
    /// `cancelled`: the user stopped it (not a failure).
    case modelDownloadFinished(modelId: String, error: String?, cancelled: Bool)
    case modelLoadStarted(modelId: String)
    case modelLoadChanged(modelId: String, loaded: Bool)
    case modelFactsUpdated
    case recordingStarted(meetingId: String)
    case recordingStopped(meetingId: String)
    case recordingPauseChanged(meetingId: String, paused: Bool)
    /// A recording's capture source dropped (the other keeps recording) or came back.
    case recordingSourceChanged(meetingId: String, source: MeetingSource, state: CaptureState)
    /// `levels` is the frame's bands as little-endian f32.
    case levelFrameMeasured(levels: Data, level: Float, peak: Float, speaking: Bool)
    case liveTextUpdated(meetingId: String?, committed: String, tentative: String)
    case transcriptionProgressed(meetingId: String, current: Int, total: Int)
    /// A dictation moved to `state` at `changedAt`. Its band levels have their own stream (`dictationLevels()`).
    case dictationStateChanged(id: String, state: DictationState, changedAt: Date)
    case dictationTextChanged(id: String, committed: String, tentative: String)
    /// A dictation's live text stopped; its recording is transcribed whole at Stop.
    case dictationLiveLost(id: String)
    /// The paired computer was asked to write a dictation and can't: this device does. `isMidway`: some was written there.
    case dictationTakenOver(id: String, isMidway: Bool)
    /// A dictation ended: how, why when it `failed` (only then), and its text (empty unless it ended `box` or `send`).
    case dictationEnded(id: String, ending: DictationEnding, failure: DictationFailure?, text: String)
    case speechChunkStarted(requestId: UInt64, index: Int, text: String)
    /// Read Aloud reached a mark (a sentence, a word) of chunk `chunk`: what to highlight now.
    case speechMarkStarted(requestId: UInt64, chunk: Int, mark: SpeechMark)
    /// The chosen voice failed: a system voice reads the rest.
    case speechVoiceChanged(requestId: UInt64)
    case speechFinished(requestId: UInt64)
    case hexMeetingFinished(hexMeetingId: String)
    case hexWatchChanged(state: HexWatchState)
    case notificationAnswered(noticeId: String, action: String, userInfo: [String: String])
    case settingChanged(SettingKey)
    case providersChanged(provider: String)
    case permissionsChanged
    case mcpServerUpdated(server: String)
    case mcpHostChanged
}
