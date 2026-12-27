#if os(iOS)
    import SwiftUI
    import UIKit

    /// The keyboard's four rows of keys: one page of characters, and the keys that act beside and under them.
    struct KeyRows: View {
        let typing: KeyTyping
        let words: DictationKeyboard.Words
        /// Weak: it holds this view.
        private(set) weak var switcher: UIInputViewController?
        let onKey: (DictationKeyboard.Key) -> Void
        @Environment(\.verticalSizeClass) private var height

        var body: some View {
            GeometryReader { place in
                let key = place.size.width / Layout.keyColumns
                let rows = typing.page.rows
                VStack(spacing: .zero) {
                    characters(rows[0], each: key)
                    characters(rows[1], each: key)
                    HStack(spacing: .zero) {
                        turn.frame(width: key * Layout.keyWide)
                        characters(rows[2], each: key * Layout.keyMiddle / CGFloat(rows[2].count))
                        delete.frame(width: key * Layout.keyWide)
                    }
                    HStack(spacing: .zero) {
                        page(typing.page == .letters ? .numbers : .letters).frame(width: key * Layout.keyWide)
                        if let switcher { SwitchKey(switcher).frame(width: key * Layout.keyWide) }
                        KeyCap(label: words.space) {
                            onKey(.space)
                        } face: {
                            Text(words.space).font(Typography.callout)
                        }
                        KeyCap(label: words.newLine, isQuiet: true) {
                            onKey(.newLine)
                        } face: {
                            Text(words.newLine).font(Typography.callout)
                        }
                        .frame(width: key * Layout.keyReturn)
                    }
                }
            }
            .frame(height: Layout.keyRows * (height == .compact ? Layout.keyRowCompact : Layout.keyRow))
        }

        private func characters(_ row: [String], each width: CGFloat) -> some View {
            HStack(spacing: .zero) {
                ForEach(row, id: \.self) { key in
                    let shown = typing.shift == .off ? key : key.uppercased()
                    KeyCap(label: shown) {
                        onKey(.type(key))
                    } face: {
                        Text(shown).font(Typography.keyCap)
                    }
                    .frame(width: width)
                }
            }
            .frame(maxWidth: .infinity)
        }

        /// Beside the third row: shift with the letters, the other characters with the rest.
        @ViewBuilder private var turn: some View {
            switch typing.page {
            case .letters: shift
            case .numbers: page(.symbols)
            case .symbols: page(.numbers)
            }
        }

        private var shift: some View {
            KeyCap(label: Self.shift, isQuiet: true, isOn: typing.shift != .off) {
                onKey(.shift)
            } face: {
                switch typing.shift {
                case .off: Image(systemName: "shift")
                case .once: Image(systemName: "shift.fill")
                case .locked: Image(systemName: "capslock.fill")
                }
            }
        }

        /// A button of its own: held, it goes on deleting.
        private var delete: some View {
            Button {
                onKey(.delete)
            } label: {
                Image(systemName: "delete.left").keyFace(Palette.quietKey)
            }
            .buttonStyle(.plain)
            .buttonRepeatBehavior(.enabled)
            .accessibilityLabel(words.delete)
        }

        private func page(_ page: KeyTyping.Page) -> some View {
            KeyCap(label: Self.name(page), isQuiet: true) {
                onKey(.page(page))
            } face: {
                Text(verbatim: Self.sign(page)).font(Typography.callout)
            }
        }

        private static let shift = String(localized: "Shift")

        private static func name(_ page: KeyTyping.Page) -> String {
            switch page {
            case .letters: String(localized: "Letters")
            case .numbers: String(localized: "Numbers")
            case .symbols: String(localized: "Symbols")
            }
        }

        private static func sign(_ page: KeyTyping.Page) -> String {
            switch page {
            case .letters: "ABC"
            case .numbers: "123"
            case .symbols: "#+="
            }
        }
    }

    /// One key: it acts as the finger lands, and is darker until it lifts.
    private struct KeyCap<Face: View>: View {
        let label: String
        var isQuiet = false
        var isOn = false
        let action: () -> Void
        @ViewBuilder let face: Face
        @State private var isPressed = false

        var body: some View {
            face
                .keyFace(isOn ? Palette.keyOn : isQuiet ? Palette.quietKey : Palette.key, isOn: isOn)
                .opacity(isPressed ? Palette.disabledDim : 1)
                .accessibilityHidden(true)
                .overlay { KeyTouch(label: label, isOn: isOn, isPressed: $isPressed, action: action) }
        }
    }

    extension View {
        /// A key's cap, its share of the gaps round it: a touch between two keys belongs to one of them.
        fileprivate func keyFace(_ ground: Color, isOn: Bool = false) -> some View {
            foregroundStyle(isOn ? Palette.onKey : Palette.primaryText)
                .lineLimit(1)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(ground, in: .rect(cornerRadius: Radius.block))
                .padding(.horizontal, Layout.keyInset.width)
                .padding(.vertical, Layout.keyInset.height)
                .contentShape(.rect)
        }
    }

    /// Takes a touch as it lands, so letters typed with two thumbs come in the order they were pressed.
    private struct KeyTouch: UIViewRepresentable {
        let label: String
        let isOn: Bool
        @Binding var isPressed: Bool
        let action: () -> Void

        func makeCoordinator() -> Coordinator { Coordinator(self) }

        func makeUIView(context: Context) -> UIButton {
            let button = UIButton(type: .custom)
            let coordinator = context.coordinator
            button.addTarget(coordinator, action: #selector(Coordinator.press), for: .touchDown)
            button.addTarget(
                coordinator, action: #selector(Coordinator.lift),
                for: [.touchUpInside, .touchUpOutside, .touchCancel])
            return button
        }

        func updateUIView(_ button: UIButton, context: Context) {
            context.coordinator.touch = self
            button.accessibilityLabel = label
            button.accessibilityTraits = isOn ? [.keyboardKey, .selected] : .keyboardKey
        }

        @MainActor final class Coordinator: NSObject {
            var touch: KeyTouch

            init(_ touch: KeyTouch) {
                self.touch = touch
            }

            @objc func press() {
                touch.isPressed = true
                touch.action()
            }

            @objc func lift() { touch.isPressed = false }
        }
    }

    /// iOS's globe: a tap goes to the next keyboard, a hold lists them all, as `UIInputViewController` does it.
    private struct SwitchKey: UIViewRepresentable {
        private weak var switcher: UIInputViewController?

        init(_ switcher: UIInputViewController) {
            self.switcher = switcher
        }

        func makeUIView(context: Context) -> UIButton {
            let button = UIButton(type: .system)
            button.setImage(UIImage(systemName: "globe"), for: .normal)
            button.tintColor = UIColor(Palette.primaryText)
            button.accessibilityLabel = String(localized: "Next keyboard")
            button.addTarget(
                switcher, action: #selector(UIInputViewController.handleInputModeList(from:with:)),
                for: .allTouchEvents)
            return button
        }

        func updateUIView(_ button: UIButton, context: Context) {}
    }
#endif
