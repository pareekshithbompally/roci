import AppKit

/// The dictation HUD's two tones, macOS's own named system sounds.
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
