import AppKit

/// The dictation HUD's two tones, macOS's own named system sounds (`NSSound(named:)` finds them in
/// `/System/Library/Sounds`; they are played, never copied into the app). The start tone sounds once the microphone is
/// live and the stop tone once it has closed after Stop's tail, never while it listens, so neither is recorded (Hex,
/// `anomalyco/hex` `src/dictation/audio/first_audio.rs`).
@MainActor
enum DictationSounds {
    private static let start = NSSound(named: "Tink")
    private static let stop = NSSound(named: "Pop")
    /// Quiet: a cue beside the work, not an alert.
    private static let volume: Float = 0.35

    static func playStart() { play(start) }
    static func playStop() { play(stop) }

    private static func play(_ sound: NSSound?) {
        guard let sound else { return }
        sound.stop()
        sound.volume = volume
        sound.play()
    }
}
