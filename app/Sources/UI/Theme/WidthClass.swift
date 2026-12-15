import SwiftUI

/// How much room a view has, from its own width, as iOS's size classes say it: `compact` (the side pane, a narrow
/// window, a phone) lays out as on a phone, `regular` as on the Mac. Margins and text scale follow it.
public enum WidthClass: Sendable {
    case compact, regular

    /// The margin between a view's edges and its content.
    public var gutter: CGFloat { self == .compact ? Spacing.roomy : Layout.sectionGap }

    /// The scale its text reads at.
    public var textScale: CGFloat { self == .compact ? Typography.compactScale : 1 }

    init(width: CGFloat) {
        self = width > 0 && width < Layout.compactWidth ? .compact : .regular
    }
}

extension EnvironmentValues {
    /// The width class of the nearest view above that measures one; `regular` where none does.
    @Entry public var widthClass: WidthClass = .regular
}

extension View {
    /// Measures this view's width: what it holds reads the width class and its text scale; `widthClass`, when given,
    /// tells the view itself.
    public func measuresWidthClass(_ widthClass: Binding<WidthClass>? = nil) -> some View {
        modifier(WidthClassReader(reported: widthClass))
    }
}

private struct WidthClassReader: ViewModifier {
    let reported: Binding<WidthClass>?
    @State private var measured: WidthClass

    /// Starts from the class the view was given, so its first frame is already in it.
    init(reported: Binding<WidthClass>?) {
        self.reported = reported
        _measured = State(initialValue: reported?.wrappedValue ?? .regular)
    }

    func body(content: Content) -> some View {
        content
            .environment(\.widthClass, measured)
            .environment(\.textScale, measured.textScale)
            .onGeometryChange(for: WidthClass.self) {
                WidthClass(width: $0.size.width)
            } action: {
                measured = $0
                reported?.wrappedValue = $0
            }
    }
}
