#if os(iOS)
    import UIKit

    /// The keys, drawn as one view that takes every finger itself, so a press redraws one key and waits for nothing.
    /// A letter is typed as its finger lifts or the next one lands; dragged on to other letters it is a swipe. The other
    /// keys act as the finger lands.
    final class KeySurface: UIView {
        /// What a finger on the keys is doing.
        private struct Press {
            let key: KeyLayout.Placed
            var path: [CGPoint]
            var isSwipe = false
            /// It has had its effect, and only shows until the finger lifts.
            var isDone: Bool
        }

        var onKey: (KeyboardKey) -> Void = { _ in }
        private var layout: KeyLayout?
        private var metrics: KeyboardMetrics?
        private var canSwipe = false
        /// In the order the fingers landed.
        private var presses: [(finger: ObjectIdentifier, press: Press)] = []
        private var repeating: Task<Void, Never>?
        private let bubble = KeyBubble()
        private let trail = CAShapeLayer()
        private var globe: UIButton?
        /// Points of a swipe's path that its trail shows.
        private static let trailLength = 24
        private static let trailWidth: CGFloat = 5

        override init(frame: CGRect) {
            super.init(frame: frame)
            backgroundColor = .clear
            isMultipleTouchEnabled = true
            contentMode = .redraw
            trail.fillColor = nil
            trail.lineWidth = Self.trailWidth
            trail.lineCap = .round
            trail.lineJoin = .round
            layer.addSublayer(trail)
            addSubview(bubble)
            registerForTraitChanges([UITraitUserInterfaceStyle.self]) { (view: KeySurface, _) in view.setNeedsDisplay()
            }
        }

        @available(*, unavailable)
        required init?(coder: NSCoder) { nil }

        /// `switcher`: what goes to the next keyboard, where iOS asks this one to.
        func show(_ layout: KeyLayout, metrics: KeyboardMetrics, canSwipe: Bool, switcher: UIInputViewController?) {
            self.canSwipe = canSwipe
            guard layout != self.layout || metrics != self.metrics else { return }
            self.layout = layout
            self.metrics = metrics
            placeGlobe(switcher)
            let keys: [Any] = layout.keys.map { KeyElement($0, in: self) }
            accessibilityElements = globe.map { keys + [$0] } ?? keys
            setNeedsDisplay()
        }

        // MARK: Drawing

        override func draw(_ rect: CGRect) {
            guard let layout, let metrics else { return }
            let held = presses.filter { !$0.press.isSwipe }.map(\.press.key.key)
            for key in layout.keys where key.frame.intersects(rect) {
                UIColor(held.contains(key.key) ? Palette.heldKey : Palette.key).setFill()
                UIBezierPath(roundedRect: key.frame, cornerRadius: metrics.radius).fill()
                draw(key.face, in: key, metrics)
            }
        }

        private func draw(_ face: KeyLayout.Placed.Face, in key: KeyLayout.Placed, _ metrics: KeyboardMetrics) {
            let ink = UIColor(Palette.primaryText)
            switch face {
            case .blank: break
            case .symbol(let name):
                let image = UIImage(systemName: name, withConfiguration: metrics.symbol)?.withTintColor(ink)
                image?.draw(at: Self.centre(image?.size ?? .zero, in: key.frame))
            case .text(let text):
                let look: [NSAttributedString.Key: Any] = [
                    .font: key.character == nil ? metrics.word : metrics.letter, .foregroundColor: ink,
                ]
                let text = NSAttributedString(string: text, attributes: look)
                text.draw(at: Self.centre(text.size(), in: key.frame))
            }
        }

        private static func centre(_ size: CGSize, in frame: CGRect) -> CGPoint {
            CGPoint(x: frame.midX - size.width / 2, y: frame.midY - size.height / 2)
        }

        private func placeGlobe(_ switcher: UIInputViewController?) {
            globe?.removeFromSuperview()
            globe = nil
            guard let switcher, let metrics, let frame = layout?.globe else { return }
            let button = UIButton(type: .system)
            button.frame = frame
            button.backgroundColor = UIColor(Palette.key)
            button.layer.cornerRadius = metrics.radius
            button.setImage(UIImage(systemName: "globe", withConfiguration: metrics.symbol), for: .normal)
            button.tintColor = UIColor(Palette.primaryText)
            button.accessibilityLabel = String(localized: "Next keyboard")
            button.addTarget(
                switcher, action: #selector(UIInputViewController.handleInputModeList(from:with:)), for: .allTouchEvents
            )
            insertSubview(button, belowSubview: bubble)
            globe = button
        }

        // MARK: Fingers

        override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
            for touch in touches.sorted(by: { $0.timestamp < $1.timestamp }) {
                finishOpenPresses()
                let point = touch.location(in: self)
                guard let key = layout?.findKey(at: point) else { continue }
                UIDevice.current.playInputClick()
                let types = key.character != nil
                presses.append((ObjectIdentifier(touch), Press(key: key, path: [point], isDone: !types)))
                setNeedsDisplay(key.frame)
                if types { showBubble(over: key) } else { act(key) }
            }
        }

        override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
            for touch in touches {
                guard let at = find(touch), !presses[at].press.isDone, canSwipe else { continue }
                let points = (event?.coalescedTouches(for: touch) ?? [touch]).map { $0.location(in: self) }
                presses[at].press.path += points
                follow(at)
            }
        }

        override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
            for touch in touches {
                guard let at = find(touch) else { continue }
                finish(at)
                lift(at)
            }
        }

        override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
            for at in touches.compactMap(find).sorted(by: >) { lift(at) }
        }

        private func find(_ touch: UITouch) -> Int? { presses.firstIndex { $0.finger == ObjectIdentifier(touch) } }

        /// Past the next letter, a press is a swipe.
        private func follow(_ at: Int) {
            let press = presses[at].press
            guard let layout, let start = press.path.first, let end = press.path.last else { return }
            if !press.isSwipe {
                guard hypot(end.x - start.x, end.y - start.y) > layout.pitch else { return }
                presses[at].press.isSwipe = true
                bubble.isHidden = true
                setNeedsDisplay(press.key.frame)
            }
            let line = UIBezierPath()
            let shown = press.path.suffix(Self.trailLength)
            line.move(to: shown.first ?? end)
            for point in shown.dropFirst() { line.addLine(to: point) }
            trail.strokeColor = UIColor(Palette.secondaryText).resolvedColor(with: traitCollection).cgColor
            trail.path = line.cgPath
        }

        /// The letters still held come before what the next finger does.
        private func finishOpenPresses() { for at in presses.indices { finish(at) } }

        private func finish(_ at: Int) {
            let press = presses[at].press
            guard !press.isDone, let layout, let start = press.path.first else { return }
            presses[at].press.isDone = true
            if press.isSwipe {
                trail.path = nil
                onKey(.swipe(press.path.map(layout.place)))
            } else if let character = press.key.character {
                onKey(.type(character, at: layout.place(start)))
            }
        }

        private func lift(_ at: Int) {
            let press = presses.remove(at: at).press
            if press.key.key == .delete { repeating?.cancel() }
            if press.isSwipe { trail.path = nil }
            if bubble.key == press.key { bubble.isHidden = true }
            setNeedsDisplay(press.key.frame)
        }

        /// Delete goes on while it is held.
        private func act(_ key: KeyLayout.Placed) {
            onKey(key.key)
            guard key.key == .delete else { return }
            repeating?.cancel()
            repeating = Task { [weak self] in
                try? await Task.sleep(for: Motion.keyHold)
                while !Task.isCancelled, let self {
                    onKey(key.key)
                    try? await Task.sleep(for: Motion.keyRepeat)
                }
            }
        }

        private func showBubble(over key: KeyLayout.Placed) {
            guard let metrics, case .text(let letter) = key.face else { return }
            bubble.show(letter, over: key, metrics: metrics, in: bounds)
        }
    }

    /// The letter that rises from under a finger.
    private final class KeyBubble: UIView {
        private(set) var key: KeyLayout.Placed?
        private let label = UILabel()

        init() {
            super.init(frame: .zero)
            isHidden = true
            isUserInteractionEnabled = false
            backgroundColor = UIColor(Palette.keyBubble)
            layer.shadowColor = UIColor(Palette.shadow).cgColor
            layer.shadowOpacity = 1
            layer.shadowOffset = .zero
            label.textAlignment = .center
            label.textColor = UIColor(Palette.primaryText)
            addSubview(label)
        }

        @available(*, unavailable)
        required init?(coder: NSCoder) { nil }

        func show(_ letter: String, over key: KeyLayout.Placed, metrics: KeyboardMetrics, in bounds: CGRect) {
            self.key = key
            let width = metrics.bubble.width * key.frame.width
            let x = min(max(key.frame.midX - width / 2, bounds.minX), bounds.maxX - width)
            frame = CGRect(
                x: x, y: key.frame.minY - metrics.bubble.height, width: width, height: metrics.bubble.height)
            layer.cornerRadius = metrics.bubbleRadius
            label.frame = self.bounds
            label.font = metrics.bubbleLetter
            label.text = letter
            isHidden = false
        }
    }

    /// A key as VoiceOver and Voice Control press it.
    private final class KeyElement: UIAccessibilityElement {
        private let key: KeyLayout.Placed

        init(_ key: KeyLayout.Placed, in surface: KeySurface) {
            self.key = key
            super.init(accessibilityContainer: surface)
            accessibilityLabel = key.name
            accessibilityFrameInContainerSpace = key.frame
            accessibilityTraits =
                key.key == .shift && key.face != .symbol("shift") ? [.keyboardKey, .selected] : .keyboardKey
        }

        override func accessibilityActivate() -> Bool {
            (accessibilityContainer as? KeySurface)?.press(key)
            return true
        }
    }

    extension KeySurface {
        /// A press with no finger: in the middle of the key.
        fileprivate func press(_ key: KeyLayout.Placed) {
            guard let character = key.character, let layout else { return onKey(key.key) }
            onKey(.type(character, at: layout.place(CGPoint(x: key.frame.midX, y: key.frame.midY))))
        }
    }
#endif
