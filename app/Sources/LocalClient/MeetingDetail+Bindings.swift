import Bindings
import Client
import Foundation

extension MeetingDetail {
    init(_ value: Bindings.MeetingDetail) {
        self.init(
            id: value.id, title: value.title, inputSource: value.inputSource, phase: MeetingPhase(value.phase),
            nextStep: value.nextStep.map(MeetingStep.init), canRetranscribe: value.canRetranscribe,
            isTextSettled: value.isTextSettled, canRestore: value.canRestore,
            transcriptModel: value.transcriptModel.map(ModelRef.init),
            calendarEventId: value.calendarEventId, participants: value.participants, guests: value.guests,
            names: value.names,
            createdAt: Date(unixMs: value.createdAt), updatedAt: Date(unixMs: value.updatedAt),
            categories: value.categories, audioRemovedAt: value.audioRemovedAt.map { Date(unixMs: $0) },
            stopReason: value.stopReason.map(StopReason.init),
            turns: value.turns.map(Turn.init), turnCount: Int(value.turnCount),
            summary: value.summary.map(MeetingSummary.init),
            recordings: value.recordings.map(Recording.init), notes: MeetingNotes(value.notes))
    }
}
