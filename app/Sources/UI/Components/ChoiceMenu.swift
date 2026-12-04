import SwiftUI

/// A popover list of choices with icons, a second line, a check on the chosen one and a hover highlight: the app's
/// own menus (model, thinking level, tools), not the system's pop-up buttons.
public struct ChoiceMenu<ID: Hashable>: View {
    public struct Item: Identifiable {
        public var id: ID
        public var title: String
        public var subtitle: String?
        public var systemImage: String?
        public var isEnabled: Bool

        public init(id: ID, title: String, subtitle: String? = nil, systemImage: String? = nil, isEnabled: Bool = true)
        {
            self.id = id
            self.title = title
            self.subtitle = subtitle
            self.systemImage = systemImage
            self.isEnabled = isEnabled
        }
    }

    public struct Section: Identifiable {
        public var id: String { title ?? items.first.map { "\($0.id)" } ?? "" }
        public var title: String?
        public var items: [Item]

        public init(title: String? = nil, items: [Item]) {
            self.title = title
            self.items = items
        }
    }

    private let sections: [Section]
    private let selected: ID?
    private let onChoose: (ID) -> Void

    public init(sections: [Section], selected: ID?, onChoose: @escaping (ID) -> Void) {
        self.sections = sections
        self.selected = selected
        self.onChoose = onChoose
    }

    public var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                ForEach(sections) { section in
                    if let title = section.title {
                        Text(title)
                            .font(Typography.caption)
                            .foregroundStyle(Palette.tertiaryText)
                            .padding(.horizontal, Spacing.snug)
                            .padding(.top, Spacing.small)
                    }
                    ForEach(section.items) { item in row(item) }
                }
            }
            .padding(Spacing.xSmall)
        }
        .frame(minWidth: Layout.menuMinWidth, maxWidth: Layout.menuMaxWidth, maxHeight: Layout.menuMaxHeight)
        .fixedSize(horizontal: false, vertical: true)
    }

    private func row(_ item: Item) -> some View {
        Button {
            onChoose(item.id)
        } label: {
            VStack(alignment: .leading, spacing: 0) {
                Row(item.title, systemImage: item.systemImage) {
                    if item.id == selected {
                        Image(systemName: "checkmark")
                            .font(.system(size: IconSize.xSmall, weight: .semibold))
                            .foregroundStyle(Palette.copper)
                    }
                }
                if let subtitle = item.subtitle {
                    Text(subtitle)
                        .font(Typography.caption)
                        .foregroundStyle(Palette.tertiaryText)
                        .padding(
                            .leading, Spacing.snug + (item.systemImage == nil ? 0 : IconSize.small + Spacing.small)
                        )
                        .padding(.bottom, Spacing.xSmall)
                }
            }
        }
        .buttonStyle(.plain)
        .disabled(!item.isEnabled)
        .opacity(item.isEnabled ? 1 : Self.disabledOpacity)
    }

    private static var disabledOpacity: Double { 0.45 }
}
