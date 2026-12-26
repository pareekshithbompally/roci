import ActivityKit
import Client

/// The Live Activity of a dictation, or of the microphone kept open for the keyboard.
struct DictationAttributes: ActivityAttributes {
    typealias ContentState = PhoneSpeechActivity
}
