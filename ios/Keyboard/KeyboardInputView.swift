import UIKit

/// The keyboard's own view: iOS plays the key click, as Settings has it, only for one that says it clicks.
final class KeyboardInputView: UIInputView, UIInputViewAudioFeedback {
    var enableInputClicksWhenVisible: Bool { true }
}
