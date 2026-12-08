import AppKit
import Features
import SwiftUI
import UI

/// The dictation HUD's window (`anomalyco/hex` `src/rune_hud/macos.rs`): a borderless panel that never takes focus or a
/// click, on every Space and over full-screen apps, centred under the menu bar (and the notch) of the screen with the
/// pointer. Its content brings the HUD in and out (`DictationHUDHost`); the panel is ordered in just before the HUD
/// comes and out once it has gone. Esc cancels from any app while the dictation listens.
@MainActor
final class DictationPanel {
    /// Room for the pill and its live words under it, with margin for the spring's overshoot and the glass's own edge.
    static let size = CGSize(
        width: Layout.dictationHUDTextWidth + 2 * Spacing.large,
        // The words' capsule is about the pill's height.
        height: Layout.dictationHUDHeight + Layout.dictationHUDTextGap + Layout.dictationHUDHeight + 2 * Spacing.large)

    private let voice: VoiceViewModel
    private let panel: NSPanel
    /// The HUD's phase as last heard, for its tones.
    private var heard: VoicePill.Phase?

    init(voice: VoiceViewModel) {
        self.voice = voice
        panel = NSPanel(
            contentRect: NSRect(origin: .zero, size: Self.size), styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered, defer: true)
        panel.isFloatingPanel = true
        panel.level = .statusBar
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        panel.ignoresMouseEvents = true
        panel.hidesOnDeactivate = false
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = false
        panel.contentView = NSHostingView(
            rootView: DictationHUDHost(
                voice: voice, onShow: { [weak self] in self?.show() }, onGone: { [weak self] in self?.hide() }))
        GlobalHotKeys.registerDictationCancel { [weak voice] in voice?.cancel() }
        follow()
    }

    /// Holds Esc system-wide only while the dictation listens, and sounds its tones.
    private func follow() {
        withObservationTracking {
            GlobalHotKeys.setDictationCancel(active: voice.isCapturingAnywhere)
            sound(voice.isHUDUp ? voice.phase : nil)
        } onChange: { [weak self] in
            Task { @MainActor in self?.follow() }
        }
    }

    /// The start tone once the microphone is live, the stop tone once it has closed after listening.
    private func sound(_ phase: VoicePill.Phase?) {
        defer { heard = phase }
        guard phase != heard else { return }
        if phase == .recording { DictationSounds.playStart() }
        if phase == .transcribing, heard == .recording { DictationSounds.playStop() }
    }

    /// Where the panel sits on screen (the lab records it).
    var frame: NSRect {
        place()
        return panel.frame
    }

    private func show() {
        guard !panel.isVisible else { return }
        place()
        panel.orderFrontRegardless()
    }

    private func hide() {
        panel.orderOut(nil)
    }

    /// Under the menu bar of the screen with the pointer: its visible frame already ends below the menu bar and notch.
    private func place() {
        let pointer = NSEvent.mouseLocation
        guard let screen = NSScreen.screens.first(where: { NSMouseInRect(pointer, $0.frame, false) }) ?? NSScreen.main
        else { return }
        // The pill sits `Spacing.large` inside the panel's top edge (`DictationHUDHost`).
        let top = screen.visibleFrame.maxY - Layout.dictationHUDTop + Spacing.large
        panel.setFrameOrigin(NSPoint(x: screen.frame.midX - Self.size.width / 2, y: top - Self.size.height))
    }
}

/// The panel's content and the HUD's one animation owner: it follows the voice model's `isHUDUp`, asks for the panel
/// before the HUD comes in, animates it in and out on `Motion.Voice.morph`, and lets the panel go when the leaving
/// animation has finished.
private struct DictationHUDHost: View {
    let voice: VoiceViewModel
    let onShow: () -> Void
    let onGone: () -> Void
    @State private var isUp = false
    @AppStorage(Appearance.storageKey) private var appearance = Appearance.system
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        DictationHUD(
            isUp: isUp, phase: voice.phase, levels: voice.levels, label: voice.label, outcome: voice.hudOutcome,
            committed: voice.committed, tentative: voice.tentative
        )
        .padding(.top, Spacing.large)
        .frame(width: DictationPanel.size.width, height: DictationPanel.size.height, alignment: .top)
        .preferredColorScheme(appearance.colorScheme)
        .onChange(of: voice.isHUDUp) { _, up in
            if up { onShow() }
            withAnimation(Motion.Voice.animation(Motion.Voice.morph, reduceMotion: reduceMotion)) {
                isUp = up
            } completion: {
                // A dictation started again while this one left keeps the panel.
                if !up, !voice.isHUDUp { onGone() }
            }
        }
    }
}
