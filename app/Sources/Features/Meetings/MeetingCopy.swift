import Client
import Foundation

/// Every word the meeting page shows.
enum MeetingCopy {
    static let untitled = String(localized: "Untitled Meeting")
    static let loadFailed = String(localized: "Couldn’t load the meeting")
    static let actionFailed = String(localized: "Couldn’t do that. Try again.")
    static let notesNotSaved = String(localized: "Your notes aren’t saved yet. They’ll be saved again as you write.")
    static let alreadyRunning = String(localized: "This meeting is already being worked on.")

    /// The tabs, and the Meeting tab's sections.
    static let summary = String(localized: "Summary")
    static let transcript = String(localized: "Transcript")
    static let meeting = String(localized: "Meeting")
    static let chapters = String(localized: "Chapters")
    /// A chapter's time and its Copy button.
    static let playChapter = String(localized: "Play from Here")
    static let showChapter = String(localized: "Show in Transcript")
    static let copySection = String(localized: "Copy Section")
    static let find = String(localized: "Find in Meeting")
    static let turnsFailed = String(localized: "The rest of the transcript couldn't load.")
    static let findNext = String(localized: "Find Next")
    static let findPrevious = String(localized: "Find Previous")
    static func matches(_ current: Int?, of count: Int) -> String {
        count == 0 ? String(localized: "No matches") : String(localized: "\((current ?? 0) + 1) of \(count)")
    }
    static let notes = String(localized: "Notes")
    static func todos(_ open: Int) -> String {
        open == 0 ? String(localized: "To-dos") : String(localized: "To-dos (\(open))")
    }

    /// Ask and the to-do form.
    static let newTodo = String(localized: "New To-do")

    /// The ⋯ menu.
    static let more = String(localized: "Meeting Actions")
    static let correctNameEllipsis = String(localized: "Correct Name…")
    static let redoEllipsis = String(localized: "Redo…")
    static let restoreVersion = String(localized: "Restore Previous Version")
    static let copySummary = String(localized: "Copy Summary")
    static let copyTranscript = String(localized: "Copy Transcript")
    static let export = String(localized: "Export")
    static func exportAs(_ format: MeetingExport.Format) -> String { String(localized: "\(format.title)…") }
    static let showRecording = String(localized: "Show Recording in Finder")

    /// The Correct Name sheet.
    static let correctTitle = String(localized: "Correct Name")
    static let correct = String(localized: "Correct")
    static let heard = String(localized: "Heard as")
    static let heardPrompt = String(localized: "As the transcript has it")
    static let shouldBe = String(localized: "Should be")
    static let shouldBePrompt = String(localized: "The right name")
    /// Always one line, so the sheet keeps its size; nil: not counted yet.
    static func found(_ count: Int?) -> String {
        switch count {
        case nil: String(localized: "Corrected everywhere in this meeting.")
        case 0: String(localized: "Not found in this meeting.")
        case 1: String(localized: "Found once in this meeting.")
        case let count?: String(localized: "Found \(count) times in this meeting. All are corrected.")
        }
    }
    static let remember = String(localized: "Remember for future meetings")
    static let rememberFooter = String(
        localized: "Every transcript from now on is corrected too. Leave it off for an ordinary word.")

    /// The Redo sheet.
    static let redoTitle = String(localized: "Redo Meeting")
    static let redo = String(localized: "Redo")
    static let redoTranscript = String(localized: "Redo Transcript")
    static let model = String(localized: "Model")
    static func lastUsed(_ model: String) -> String { String(localized: "Used last time: \(model)") }
    static let languages = String(localized: "Languages")
    static let chooseModel = String(localized: "Choose a Model")
    /// Where the recording goes, always one line, so the sheet keeps its size.
    static func redoNote(_ scope: RedoViewModel.Scope, model: SpeechModelOption?) -> String {
        switch (scope, model) {
        case (.summary, _): String(localized: "Only the summary is redone. The transcript doesn’t change.")
        case (.transcript, nil): String(localized: "Choose a model to redo the transcript.")
        case (.transcript, let model?):
            model.sendsAudio
                ? String(localized: "The recording is sent to \(model.providerTitle).")
                : String(localized: "The audio stays on this Mac.")
        }
    }
    static let names = String(localized: "Names")
    static let addName = String(localized: "Add a name…")
    static func nameList(_ names: [String]) -> String {
        names.isEmpty ? String(localized: "None") : names.formatted(.list(type: .and, width: .narrow))
    }
    static func namesUse(_ scope: RedoViewModel.Scope, model: SpeechModelOption?) -> String {
        switch (scope, model?.terms) {
        case (.summary, _): String(localized: "Spelled this way in the summary.")
        case (.transcript, .corrected):
            String(localized: "This model can’t listen for names. The summary spells them this way.")
        case (.transcript, _): String(localized: "Listened for in the recording, and spelled this way in the summary.")
        }
    }
    static let changes = String(localized: "Changes")
    static let changeExample = String(localized: "Optional. For example: Shorter, and list each decision’s owner.")
    static let replaces = String(
        localized: "You can restore the version you have now. To-dos you ticked or edited stay.")

    /// The Summary tab.
    static let keyPoints = String(localized: "Key points")
    static let decisions = String(localized: "Decisions")
    static let nextSteps = String(localized: "Next steps")
    static let filledNotes = String(localized: "Your notes, filled in")

    /// The Transcript and Notes tabs.
    static let noTranscriptTitle = String(localized: "No Transcript Yet")
    static let noTranscript = String(localized: "The transcript appears here once the recording is transcribed.")
    static let notesPlaceholder = String(
        localized: "Type anything, before, during or after the meeting. Each line is filled in from the transcript.")
    static func pause(_ ms: Int) -> String {
        String(localized: "\(Duration.milliseconds(ms).formatted(.time(pattern: .minuteSecond))) pause")
    }

    /// The live transcript while recording.
    static let listening = String(localized: "Listening…")
    static let listeningMessage = String(localized: "What’s said appears here as it’s heard.")
    /// A recording with no live transcript: written at Stop, or (Manual) when Transcribe is chosen.
    static let recording = String(localized: "Recording")
    static func notLiveMessage(manual: Bool) -> String {
        manual
            ? String(localized: "The transcript is written when you choose Transcribe.")
            : String(localized: "The transcript is written when you stop.")
    }

    /// A capture source dropped: what stopped, and whether the other keeps recording.
    static func sourceStopped(_ source: MeetingSource) -> String {
        source == .system ? String(localized: "System audio stopped") : String(localized: "Microphone stopped")
    }
    static func sourceStoppedMessage(_ source: MeetingSource, othersRecording: Bool) -> String {
        guard othersRecording else { return String(localized: "Trying again.") }
        return source == .system
            ? String(localized: "Recording the microphone; trying again.")
            : String(localized: "Recording system audio; trying again.")
    }

    /// The recording check, on the page while notifications are off, and its automatic stop.
    static let stillRecording = String(localized: "Still recording?")
    static func nothingHeard(_ minutes: Int) -> String {
        minutes == 1
            ? String(localized: "Nothing heard for 1 minute.")
            : String(localized: "Nothing heard for \(minutes) minutes.")
    }
    static let keep = String(localized: "Keep")
    static let stopRecording = String(localized: "Stop")
    static func stoppedBySilence(_ minutes: Int) -> String {
        minutes == 1
            ? String(localized: "Stopped after 1 minute with nothing heard")
            : String(localized: "Stopped after \(minutes) minutes with nothing heard")
    }
    static func stoppedBySilenceMessage(_ phase: MeetingPhase) -> String {
        phase == .transcribed
            ? String(localized: "The transcript is saved. Summarize it when you’re ready.")
            : String(localized: "The recording is saved. Transcribe it when you’re ready.")
    }
    static let liveStopped = String(localized: "Live transcript unavailable")
    static let liveStoppedMessage = String(
        localized: "Audio is still recording safely. The transcript is written when you stop.")

    /// The calendar event it was.
    static let linkEventEllipsis = String(localized: "Link Calendar Event…")
    static let unlinkEvent = String(localized: "Unlink Calendar Event")
    static func linkEventTitle(_ day: Date) -> String {
        String(localized: "Link to an Event on \(CalendarCopy.day(day))")
    }
    static let linkEvent = String(localized: "Link")
    static let searchEvents = String(localized: "Search Events")
    static let noEvents = String(localized: "No events that day.")
    static let loadingEvents = String(localized: "Loading events…")

    /// "Wed 9 Dec · 32 min".
    static func subtitle(_ detail: MeetingDetail) -> String {
        let day = CalendarCopy.day(detail.createdAt)
        guard let seconds = detail.recordings.first?.durationSeconds, seconds > 0 else { return day }
        let minutes = max(Int((seconds / 60).rounded()), 1)
        return "\(day) · " + String(localized: "\(minutes) min")
    }

    /// A turn's time: "4:31".
    static func time(_ ms: Int) -> String {
        Duration.milliseconds(ms).formatted(.time(pattern: ms >= 3_600_000 ? .hourMinuteSecond : .minuteSecond))
    }

    /// The phase notice's words: its title (the phase's label, with transcription's n/total) and the line under it.
    static func notice(
        _ phase: MeetingPhase, progress: (current: Int, total: Int)?, hasTranscript: Bool
    ) -> (String, String)? {
        switch phase {
        case .recording, .ready: nil
        case .captured: (phase.label, String(localized: "This recording hasn’t been transcribed yet."))
        case .transcribing:
            (
                progress.map { String(localized: "Transcribing \($0.current)/\($0.total)") } ?? phase.label,
                hasTranscript
                    ? String(localized: "Your current transcript stays until the new one is ready.")
                    : String(localized: "Turning the recording into text. The summary follows.")
            )
        case .transcribed:
            (phase.label, String(localized: "The transcript is saved. The summary has not been written yet."))
        case .summarizing: (phase.label, String(localized: "Transcript done. Writing the summary."))
        case .failed(_, let error, _): (phase.label, error)
        }
    }

    /// The notice's buttons.
    static let transcribe = String(localized: "Transcribe")
    static let summarize = String(localized: "Summarize")
    static let retry = String(localized: "Retry")

    /// The notice's Run button for Rust's next step: Retry after a failure, else the step's name.
    static func run(_ step: MeetingStep, failed: Bool) -> String {
        if failed { return retry }
        return step == .transcribe ? transcribe : summarize
    }
    static let setUpAI = String(localized: "Set Up AI")
    static let stop = String(localized: "Cancel")
}
