import AppKit
import Features
import SwiftUI
import UI

/// The orb's window while dictating into another app (`anomalyco/hex` `src/rune_hud/macos.rs`): a borderless panel that
/// never takes focus or a click, on every Space and over full-screen apps, centred under the menu bar (and the notch)
/// of the screen with the pointer. It's ordered in while the orb is up and out once the orb has left, and Esc cancels
/// from any app while the dictation listens.
@MainActor
final class DictationPanel {
    private let voice: VoiceViewModel
    private let panel: NSPanel
    private var hiding: Task<Void, Never>?

    /// Room around the orb for the glass's own edge and shadow.
    static let side = Layout.dictationOrb + 2 * Spacing.large

    init(voice: VoiceViewModel) {
        self.voice = voice
        panel = NSPanel(
            contentRect: NSRect(origin: .zero, size: NSSize(width: Self.side, height: Self.side)),
            styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: true)
        panel.isFloatingPanel = true
        panel.level = .statusBar
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        panel.ignoresMouseEvents = true
        panel.hidesOnDeactivate = false
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = false
        panel.contentView = NSHostingView(rootView: DictationOrbHost(voice: voice))
        GlobalHotKeys.registerDictationCancel { [weak voice] in voice?.cancel() }
        follow()
    }

    /// Follows the voice model: shows the orb while it's up, holds Esc while the dictation listens.
    private func follow() {
        withObservationTracking {
            update(orbUp: voice.isOrbUp, capturing: voice.isCapturingAnywhere)
        } onChange: { [weak self] in
            Task { @MainActor in self?.follow() }
        }
    }

    private func update(orbUp: Bool, capturing: Bool) {
        GlobalHotKeys.setDictationCancel(active: capturing)
        if orbUp {
            hiding?.cancel()
            hiding = nil
            guard !panel.isVisible else { return }
            place()
            panel.orderFrontRegardless()
        } else if panel.isVisible, hiding == nil {
            // Out once the orb's leaving animation is done.
            hiding = Task { [weak self] in
                try? await Task.sleep(for: .seconds(Motion.Voice.softOutDuration))
                guard !Task.isCancelled, let self else { return }
                self.panel.orderOut(nil)
                self.hiding = nil
            }
        }
    }

    /// Under the menu bar of the screen with the pointer: its visible frame already ends below the menu bar and notch.
    private func place() {
        let pointer = NSEvent.mouseLocation
        guard let screen = NSScreen.screens.first(where: { NSMouseInRect(pointer, $0.frame, false) }) ?? NSScreen.main
        else { return }
        let visible = screen.visibleFrame
        let origin = NSPoint(
            x: screen.frame.midX - Self.side / 2,
            y: visible.maxY - Layout.dictationOrbTop - Self.side + Spacing.large)
        panel.setFrameOrigin(origin)
    }
}

/// The panel's content: the orb, up while the voice model has it up, in the app's appearance.
private struct DictationOrbHost: View {
    let voice: VoiceViewModel
    @AppStorage(Appearance.storageKey) private var appearance = Appearance.system

    var body: some View {
        DictationOrb(isUp: voice.isOrbUp, phase: voice.phase, bands: voice.bands, label: voice.label)
            .frame(width: DictationPanel.side, height: DictationPanel.side)
            .preferredColorScheme(appearance.colorScheme)
    }
}
