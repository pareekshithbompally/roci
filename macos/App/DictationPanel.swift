import AppKit
import Features
import SwiftUI
import UI

/// The dictation HUD's window (`anomalyco/hex` `src/rune_hud/macos.rs`): a borderless panel that never takes focus, on
/// every Space and over full-screen apps, on the screen with the pointer where Overlay Position says: under the menu bar
/// (and the notch), above the Dock, or where it was last dragged on that display. Only the pill takes the pointer, to be
/// dragged; everything around it stays click-through. The pill sits in the panel's centre, so the words can hang off
/// either end, above or below; the pill and its words always stay inside the screen's usable area. Its content brings the
/// HUD in and out (`DictationHUDHost`); the panel is ordered in just before the HUD comes and out once it has gone. Esc
/// cancels from any app while the dictation listens.
@MainActor
final class DictationPanel {
    /// Room for the pill in the centre and its words hanging off either end, above or below (the words' capsule is about
    /// the pill's height), with margin for the spring's overshoot and the glass's own edge.
    static let size = CGSize(
        width: Layout.dictationHUDTextWidth + (Layout.dictationHUDTextWidth - Layout.dictationHUDWidth) + 2
            * Spacing.large,
        height: Layout.dictationHUDHeight + 2 * (Layout.dictationHUDTextGap + Layout.dictationHUDHeight + Spacing.large)
    )
    /// The pill's size, the part that takes the pointer.
    private static let pill = CGSize(width: Layout.dictationHUDWidth, height: Layout.dictationHUDHeight)

    private let voice: VoiceViewModel
    private let panel: NSPanel
    private let layout = OverlayLayout()
    /// Watching the pointer while the panel shows, so only the pill takes it.
    private var pointerWatch: [Any] = []
    /// Watching the panel move while it shows, so a dragged pill's words keep to the side and ends that fit.
    private var moveWatch: NSObjectProtocol?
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
                voice: voice, layout: layout, onShow: { [weak self] in self?.show() },
                onGone: { [weak self] in self?.hide() }, onMoved: { [weak self] in self?.settle() }))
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
        watchPointer()
        watchMoves()
    }

    private func hide() {
        panel.orderOut(nil)
        pointerWatch.forEach(NSEvent.removeMonitor)
        pointerWatch = []
        moveWatch.map(NotificationCenter.default.removeObserver)
        moveWatch = nil
    }

    /// Where Overlay Position puts the pill on the screen with the pointer: its visible frame already ends below the menu
    /// bar and notch and above the Dock. A spot remembered on a display it can't be found on any more starts at the top.
    private func place() {
        let pointer = NSEvent.mouseLocation
        guard let screen = NSScreen.screens.first(where: { NSMouseInRect(pointer, $0.frame, false) }) ?? NSScreen.main
        else { return }
        let area = screen.visibleFrame
        let inset = Layout.dictationHUDTop + Self.pill.height / 2
        let top = CGPoint(x: screen.frame.midX, y: area.maxY - inset)
        let centre: CGPoint =
            switch OverlayPosition.chosen {
            case .top: top
            case .bottom: CGPoint(x: screen.frame.midX, y: area.minY + inset)
            case .remembered: Self.remembered(on: screen) ?? top
            }
        put(centre, on: screen)
    }

    /// The pill let go after a drag: kept inside its screen, remembered there, and Overlay Position now remembers it.
    private func settle() {
        let centre = CGPoint(x: panel.frame.midX, y: panel.frame.midY)
        guard let screen = NSScreen.screens.first(where: { NSMouseInRect(centre, $0.frame, false) }) ?? panel.screen
        else { return }
        put(centre, on: screen)
        let kept = CGPoint(x: panel.frame.midX - screen.frame.minX, y: panel.frame.midY - screen.frame.minY)
        UserDefaults.standard.set([kept.x, kept.y], forKey: Self.rememberedKey(screen))
        UserDefaults.standard.set(OverlayPosition.remembered.rawValue, forKey: OverlayPosition.storageKey)
    }

    /// The pill's centre at `centre`, held inside the screen's usable area, the words on the side and ends that fit.
    private func put(_ centre: CGPoint, on screen: NSScreen) {
        let area = Self.usable(screen)
        let x = min(max(centre.x, area.minX + Self.pill.width / 2), area.maxX - Self.pill.width / 2)
        let y = min(max(centre.y, area.minY + Self.pill.height / 2), area.maxY - Self.pill.height / 2)
        arrange(CGPoint(x: x, y: y), on: screen)
        panel.setFrameOrigin(NSPoint(x: x - Self.size.width / 2, y: y - Self.size.height / 2))
    }

    /// The words on the side and ends that fit for the pill centred at `centre`: below it in the screen's top half, above
    /// it in the bottom half; centred, unless they would cross an edge, when the ends on that side line up instead.
    private func arrange(_ centre: CGPoint, on screen: NSScreen) {
        let area = Self.usable(screen)
        let reach = Layout.dictationHUDTextWidth / 2
        let alignment: HorizontalAlignment =
            centre.x - reach < area.minX ? .leading : centre.x + reach > area.maxX ? .trailing : .center
        let above = centre.y < screen.visibleFrame.midY
        // Set only on a change: a drag moves the panel many times a second.
        if layout.wordsAlignment != alignment { layout.wordsAlignment = alignment }
        if layout.wordsAbove != above { layout.wordsAbove = above }
    }

    /// The part of `screen` the pill and its words keep inside.
    private static func usable(_ screen: NSScreen) -> NSRect {
        screen.visibleFrame.insetBy(dx: Layout.dictationHUDTop, dy: Layout.dictationHUDTop)
    }

    /// Re-arranges the words each time the panel moves, as the pill is dragged.
    private func watchMoves() {
        // Posted on the main thread, from the panel's own moves.
        let moved: @Sendable () -> Void = { [weak self] in MainActor.assumeIsolated { self?.arrangeWhereItIs() } }
        moveWatch = NotificationCenter.default.addObserver(
            forName: NSWindow.didMoveNotification, object: panel, queue: .main
        ) { _ in moved() }
    }

    private func arrangeWhereItIs() {
        let centre = CGPoint(x: panel.frame.midX, y: panel.frame.midY)
        guard let screen = NSScreen.screens.first(where: { NSMouseInRect(centre, $0.frame, false) }) ?? panel.screen
        else { return }
        arrange(centre, on: screen)
    }

    /// Lets the pointer through everywhere but the pill, as it moves over any app or this one.
    private func watchPointer() {
        // Both monitors call on the main thread.
        let follow: @Sendable () -> Void = { [weak self] in MainActor.assumeIsolated { self?.letPointerThrough() } }
        letPointerThrough()
        if let global = NSEvent.addGlobalMonitorForEvents(matching: .mouseMoved, handler: { _ in follow() }) {
            pointerWatch.append(global)
        }
        if let local = NSEvent.addLocalMonitorForEvents(
            matching: .mouseMoved,
            handler: { event in
                follow()
                return event
            })
        {
            pointerWatch.append(local)
        }
    }

    private func letPointerThrough() {
        let pill = NSRect(
            x: panel.frame.midX - Self.pill.width / 2, y: panel.frame.midY - Self.pill.height / 2,
            width: Self.pill.width, height: Self.pill.height)
        panel.ignoresMouseEvents = !NSMouseInRect(NSEvent.mouseLocation, pill, false)
    }

    /// Where the pill was last left on `screen`, from that screen's corner; nil when it never was.
    private static func remembered(on screen: NSScreen) -> CGPoint? {
        guard let kept = UserDefaults.standard.array(forKey: rememberedKey(screen)) as? [Double], kept.count == 2 else {
            return nil
        }
        return CGPoint(x: screen.frame.minX + kept[0], y: screen.frame.minY + kept[1])
    }

    /// The remembered spot's key for `screen`, by its display.
    private static func rememberedKey(_ screen: NSScreen) -> String {
        let display = screen.deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] as? NSNumber
        return "\(OverlayPosition.storageKey).\(display?.stringValue ?? "main")"
    }
}

/// Where the words sit against the pill, set by the panel as it places the pill and read by the HUD.
@Observable @MainActor
private final class OverlayLayout {
    var wordsAlignment: HorizontalAlignment = .center
    var wordsAbove = false
}

/// The panel's content and the HUD's one animation owner: it follows the voice model's `isHUDUp`, asks for the panel
/// before the HUD comes in, animates it in and out on `Motion.Voice.morph`, and lets the panel go when the leaving
/// animation has finished.
private struct DictationHUDHost: View {
    let voice: VoiceViewModel
    let layout: OverlayLayout
    let onShow: () -> Void
    let onGone: () -> Void
    let onMoved: () -> Void
    @State private var isUp = false
    @AppStorage(Appearance.storageKey) private var appearance = Appearance.system
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        DictationHUD(
            isUp: isUp, phase: voice.phase, levels: voice.levels, label: voice.label, outcome: voice.hudOutcome,
            committed: voice.committed, tentative: voice.tentative, wordsAlignment: layout.wordsAlignment,
            wordsAbove: layout.wordsAbove, onMoved: onMoved
        )
        .frame(width: DictationPanel.size.width, height: DictationPanel.size.height)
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
