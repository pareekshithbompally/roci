import Client

/// A quiet note on the meeting's page about the recording (spec recording-ux §2): one list, drawn in order.
public enum MeetingNotice: Hashable, Identifiable, Sendable {
    /// The live transcript stopped (a model error); the audio still records. `reason`: Rust's words.
    case liveStopped
    /// A capture source dropped; `othersRecording`: the other source is still captured.
    case sourceDropped(MeetingSource, othersRecording: Bool)
    /// The recording check, asked on the page while notifications are off.
    case stillRecording(minutes: Int)
    /// The check stopped the recording with no answer; it waits on `phase`'s next step.
    case stoppedBySilence(minutes: Int, phase: MeetingPhase)

    public var id: Self { self }
}
