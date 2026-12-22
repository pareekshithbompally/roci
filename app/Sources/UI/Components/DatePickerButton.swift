import SwiftUI

/// A toolbar button that opens a month to pick a day from, as Calendar.app's mini month; picking one closes it.
public struct DatePickerButton: View {
    private let title: String
    @Binding private var date: Date
    @State private var isPresented = false

    public init(_ title: String, date: Binding<Date>) {
        self.title = title
        _date = date
    }

    public var body: some View {
        Button(title, systemImage: "calendar") { isPresented = true }
            .help(title)
            .anchoredPopover(isPresented: $isPresented, arrowEdge: .bottom) {
                DatePicker(
                    title,
                    selection: Binding(
                        get: { date },
                        set: {
                            date = $0
                            isPresented = false
                        }), displayedComponents: .date
                )
                .datePickerStyle(.graphical)
                .labelsHidden()
                // The picked day keeps the app's accent; the toolbar button around it has macOS's colour.
                .tint(Palette.accent)
                .padding(Spacing.medium)
            }
    }
}

#Preview("Date picker button", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    DatePickerButton("Go to Date", date: .constant(.now))
        .padding(Layout.sectionGap)
        .background(Palette.page)
}
