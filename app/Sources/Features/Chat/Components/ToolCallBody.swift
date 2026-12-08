import Client
import SwiftUI
import UI

/// What a tool call shows when opened: the meetings a find returned, or its Output and the Parameters it was called
/// with.
struct ToolCallBody: View {
    let call: ToolCall

    var body: some View {
        if let meetings = call.output?.meta?.meetings, !meetings.isEmpty {
            VStack(alignment: .leading, spacing: Spacing.xSmall) {
                ForEach(meetings, id: \.id) { meeting in
                    Label {
                        Text("\(meeting.title)  \(Text(meeting.date).foregroundStyle(Palette.tertiaryText))")
                    } icon: {
                        Image(systemName: SessionSymbol.meeting).foregroundStyle(Palette.tertiaryText)
                    }
                    .font(Typography.callout)
                }
            }
        } else {
            VStack(alignment: .leading, spacing: Spacing.small) {
                if let output = call.output, !output.content.isEmpty {
                    outputBlock(output, failed: call.state == .failed)
                }
                if !call.arguments.isEmpty { parametersBlock }
            }
        }
    }

    private func outputBlock(_ output: ToolCall.Output, failed: Bool) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Text("Output")
                .font(Typography.label)
                .foregroundStyle(Palette.tertiaryText)
                .padding(.horizontal, Spacing.medium)
                .frame(minHeight: Control.small)
            Divider()
            CappedScroll(maxHeight: Layout.toolOutputMaxHeight) {
                Text(output.content)
                    .font(Typography.code)
                    .lineSpacing(Typography.codeLineSpacing)
                    .foregroundStyle(failed ? Palette.failure : Palette.primaryText)
                    .textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, Spacing.medium)
                    .padding(.vertical, Spacing.small)
            }
        }
        .background(Palette.raised, in: .rect(cornerRadius: Radius.block))
    }

    /// The arguments as "key value" pairs on wrapping lines: the key grey, the value in the text colour.
    private var parametersBlock: some View {
        VStack(alignment: .leading, spacing: Spacing.xSmall) {
            Text("Parameters").font(Typography.label).foregroundStyle(Palette.tertiaryText)
            call.arguments.enumerated().reduce(Text(verbatim: "")) { line, entry in
                let key = Text(verbatim: entry.element.name).foregroundStyle(Palette.secondaryText)
                let gap = entry.offset == 0 ? "" : Self.pairGap
                return Text("\(line)\(gap)\(key) \(entry.element.value)")
            }
            .font(Typography.callout)
            .foregroundStyle(Palette.primaryText)
            .textSelection(.enabled)
        }
    }

    private static let pairGap = "    "
}
