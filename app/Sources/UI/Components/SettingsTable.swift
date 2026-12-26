#if os(macOS)
    import SwiftUI

    /// A native table on a settings card: its column headers, then its rows, growing to `maxRows` and scrolling past them.
    public struct SettingsTable<Rows: View>: View {
        private let count: Int
        private let maxRows: Int
        private let rowHeight: CGFloat
        private let searchPrompt: String?
        @Binding private var query: String
        private let note: String?
        private let table: Rows

        /// `count`: the rows shown. `note`: a line under the headers while there are none (no match, nothing used yet).
        public init(
            count: Int, maxRows: Int = Layout.tablePageRows, rowHeight: CGFloat = Layout.tableRow,
            searchPrompt: String? = nil, query: Binding<String> = .constant(""), note: String? = nil,
            @ViewBuilder table: () -> Rows
        ) {
            self.count = count
            self.maxRows = maxRows
            self.rowHeight = rowHeight
            self.searchPrompt = searchPrompt
            _query = query
            self.note = note
            self.table = table()
        }

        private var height: CGFloat {
            guard count > 0 else { return Layout.tableHeader }
            return Layout.tableHeader + 2 * Layout.tableInset + rowHeight * CGFloat(min(count, maxRows))
        }

        // One row of its card: the table draws its own lines, so the card adds none beside them.
        public var body: some View {
            VStack(spacing: 0) {
                if let searchPrompt {
                    TextField(searchPrompt, text: $query)
                        .textFieldStyle(.roundedBorder)
                        .padding(.horizontal, Spacing.medium)
                        .padding(.vertical, Spacing.small)
                }
                table
                    .tableStyle(.inset(alternatesRowBackgrounds: false))
                    .scrollContentBackground(.hidden)
                    // The card draws the line under the rows; the table's own would double it.
                    .listRowSeparator(.hidden)
                    .scrollDisabled(count <= maxRows)
                    .frame(height: height)
                if count == 0, let note {
                    Text(note)
                        .font(Typography.callout)
                        .foregroundStyle(Palette.secondaryText)
                        .frame(maxWidth: .infinity, minHeight: Control.settingsRow)
                }
            }
        }
    }

    /// A table cell's quieter text (a row's second column): grey, and light on the selected row.
    public struct TableDetail: View {
        private let text: String

        public init(_ text: String) { self.text = text }

        public var body: some View {
            Text(text).foregroundStyle(.secondary).lineLimit(1)
        }
    }

    #Preview("Settings table", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
        VStack(spacing: Layout.sectionGap) {
            SettingsSection("With rows") {
                SettingsTable(count: 2, searchPrompt: "Search") {
                    Table([
                        EditableListSample(id: 1, name: "roci_knowledge", detail: "12"),
                        EditableListSample(id: 2, name: "roci_todo", detail: "4"),
                    ]) {
                        TableColumn("Tool", value: \.name)
                        TableColumn("Calls", value: \.detail)
                    }
                }
            }
            SettingsSection("Empty") {
                SettingsTable(count: 0, note: "No tool calls in this period.") {
                    Table([EditableListSample]()) {
                        TableColumn("Tool", value: \.name)
                        TableColumn("Calls", value: \.detail)
                    }
                }
            }
        }
        .frame(width: Layout.settingsColumn)
        .padding(Spacing.large)
        .background(Palette.page)
    }
#endif
