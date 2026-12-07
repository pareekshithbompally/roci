import Client
import Foundation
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
                if !parameters.isEmpty { parametersBlock }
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
                Text(Self.pretty(output.content))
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
            parameters.enumerated().reduce(Text(verbatim: "")) { line, entry in
                let key = Text(verbatim: entry.element.key).foregroundStyle(Palette.secondaryText)
                let gap = entry.offset == 0 ? "" : Self.pairGap
                return Text("\(line)\(gap)\(key) \(entry.element.value)")
            }
            .font(Typography.callout)
            .foregroundStyle(Palette.primaryText)
            .textSelection(.enabled)
        }
    }

    private static let pairGap = "    "

    /// Each argument as one line of text, by name: text as it is, a list joined, anything nested as JSON; none empty.
    private var parameters: [(key: String, value: String)] {
        call.input.keys.sorted().compactMap { key in
            guard let text = Self.shown(call.input[key]) else { return nil }
            return (key, text)
        }
    }

    private static func shown(_ value: Any?) -> String? {
        switch value {
        case nil, is NSNull: return nil
        case let text as String: return text.isEmpty ? nil : text
        case let list as [Any]: return list.map { "\($0)" }.joined(separator: ", ")
        case let object as [String: Any]:
            guard let data = try? JSONSerialization.data(withJSONObject: object, options: [.sortedKeys]) else {
                return nil
            }
            return String(decoding: data, as: UTF8.self)
        case let other?: return "\(other)"
        }
    }

    /// Text that parses as JSON, indented; anything else as it is.
    private static func pretty(_ content: String) -> String {
        guard let object = try? JSONSerialization.jsonObject(with: Data(content.utf8), options: [.fragmentsAllowed]),
            let data = try? JSONSerialization.data(withJSONObject: object, options: [.prettyPrinted, .sortedKeys]),
            object is [Any] || object is [String: Any]
        else { return content }
        return String(decoding: data, as: UTF8.self)
    }
}
