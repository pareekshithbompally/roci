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
    @State private var hovered: ID?

    public init(sections: [Section], selected: ID?, onChoose: @escaping (ID) -> Void) {
        self.sections = sections
        self.selected = selected
        self.onChoose = onChoose
    }

    public var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Spacing.xSmall) {
                ForEach(sections) { section in
                    if let title = section.title {
                        Text(title)
                            .font(Typography.callout.weight(.medium))
                            .foregroundStyle(Palette.secondaryText)
                            .padding(.horizontal, Spacing.small)
                            .padding(.top, Spacing.small)
                    }
                    ForEach(section.items) { item in row(item) }
                }
            }
            .padding(Spacing.small)
        }
        .frame(minWidth: Layout.menuMinWidth, maxWidth: Layout.menuMaxWidth, maxHeight: Layout.menuMaxHeight)
        .fixedSize(horizontal: false, vertical: true)
    }

    private func row(_ item: Item) -> some View {
        Button {
            onChoose(item.id)
        } label: {
            HStack(spacing: Spacing.small) {
                if let systemImage = item.systemImage {
                    Image(systemName: systemImage)
                        .foregroundStyle(Palette.secondaryText)
                        .frame(width: Layout.menuIcon)
                }
                VStack(alignment: .leading, spacing: 1) {
                    Text(item.title).font(Typography.body)
                    if let subtitle = item.subtitle {
                        Text(subtitle).font(Typography.caption).foregroundStyle(Palette.secondaryText)
                    }
                }
                Spacer(minLength: Spacing.medium)
                if item.id == selected {
                    Image(systemName: "checkmark").font(Typography.callout.weight(.semibold)).foregroundStyle(
                        Palette.copper)
                }
            }
            .padding(.horizontal, Spacing.small)
            .padding(.vertical, Spacing.xSmall + Spacing.hairline)
            .contentShape(.rect)
            .background(
                hovered == item.id && item.isEnabled ? Palette.fill : .clear, in: .rect(cornerRadius: Radius.small))
        }
        .buttonStyle(.plain)
        .disabled(!item.isEnabled)
        .opacity(item.isEnabled ? 1 : 0.45)
        .onHover { hovered = $0 ? item.id : (hovered == item.id ? nil : hovered) }
    }
}
