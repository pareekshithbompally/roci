import Client
import SwiftUI
import UI

/// One tool call: its title, how long it took, and on expand its output and parameters. Meetings a find returned and
/// the view `show` drew appear under it.
struct ToolCallRow: View {
    let call: ToolCall
    @State private var expanded = false

    var body: some View {
        VStack(alignment: .leading, spacing: Spacing.small) {
            DisclosureGroup(isExpanded: $expanded) {
                VStack(alignment: .leading, spacing: Spacing.small) {
                    if let output = call.output, !output.content.isEmpty {
                        section("Output", output.content)
                    }
                    if call.inputJson != "{}" { section("Parameters", call.inputJson) }
                }
                .padding(.top, Spacing.xSmall)
            } label: {
                HStack(spacing: Spacing.small) {
                    Image(systemName: icon)
                        .foregroundStyle(Palette.secondaryText)
                    if call.isRunning {
                        ShimmerText(ToolCallTitle.title(of: call))
                    } else {
                        Text(ToolCallTitle.title(of: call))
                            .foregroundStyle(Palette.secondaryText)
                    }
                    if let ms = call.output?.meta?.executionMs, ms > 0 {
                        Text(ToolCallTitle.duration(ms))
                            .font(Typography.caption)
                            .foregroundStyle(Palette.tertiaryText)
                    }
                    if call.output?.isError == true { StatusBadge("Failed", tone: .failure) }
                }
                .font(Typography.body)
            }
            if let meetings = call.output?.meta?.meetings, !meetings.isEmpty {
                VStack(alignment: .leading, spacing: Spacing.xSmall) {
                    ForEach(meetings, id: \.id) { meeting in
                        Label {
                            Text("\(meeting.title)  \(Text(meeting.date).foregroundStyle(Palette.tertiaryText))")
                        } icon: {
                            Image(systemName: SessionSymbol.meeting)
                        }
                        .font(Typography.callout)
                    }
                }
                .padding(.leading, Spacing.xLarge)
            }
            if let view = call.output?.meta?.view { ResultViewCard(view: view) }
        }
    }

    private var icon: String {
        if ToolCallTitle.server(of: call) != nil { return "puzzlepiece.extension" }
        switch call.name {
        case "find": return "magnifyingglass"
        case "read": return "doc.text"
        case "suggest_todo": return "checklist"
        case "suggest_memory": return "brain"
        case "show": return "chart.bar"
        case "generate_image": return "photo"
        default: return "globe"
        }
    }

    private func section(_ title: String, _ text: String) -> some View {
        VStack(alignment: .leading, spacing: Spacing.xSmall) {
            Text(title).font(Typography.caption).foregroundStyle(Palette.secondaryText)
            ScrollView {
                Text(text)
                    .font(Typography.caption.monospaced())
                    .textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(maxHeight: Layout.toolOutputMaxHeight)
            .padding(Spacing.small)
            .background(Palette.fill, in: .rect(cornerRadius: Radius.small))
        }
    }
}
