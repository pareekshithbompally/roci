import SwiftUI

#if os(macOS)
    extension ToggleStyle where Self == CheckboxToggleStyle {
        /// A tick beside a choice: the Mac's checkbox.
        public static var tick: CheckboxToggleStyle { CheckboxToggleStyle() }
    }
#else
    /// A tick beside a choice as iOS draws one: a circle, filled with a check once chosen, a finger's size to tap.
    public struct TickToggleStyle: ToggleStyle {
        public func makeBody(configuration: Configuration) -> some View {
            Button {
                configuration.isOn.toggle()
            } label: {
                HStack(spacing: Spacing.small) {
                    Image(systemName: configuration.isOn ? "checkmark.circle.fill" : "circle")
                        .font(Typography.title3)
                        .foregroundStyle(configuration.isOn ? Palette.accent : Palette.tertiaryText)
                    configuration.label
                }
                .frame(minWidth: Control.touch, minHeight: Control.touch)
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .accessibilityAddTraits(configuration.isOn ? [.isToggle, .isSelected] : .isToggle)
        }
    }

    extension ToggleStyle where Self == TickToggleStyle {
        /// A tick beside a choice.
        public static var tick: TickToggleStyle { TickToggleStyle() }
    }
#endif
