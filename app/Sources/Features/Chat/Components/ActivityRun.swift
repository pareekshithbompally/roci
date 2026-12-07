import Client
import SwiftUI
import UI

/// One run of the model's work. A lone step is its own line, flush with the reply's text; from the second step on the
/// run folds into one line: the step under way (shimmering) while the model works, then "Thought · Used 3 tools" and its
/// failures or the tools' total time. A click opens it.
struct ActivityRun: View {
    let steps: [IndexedStep]
    /// The reply's newest part while it streams (nil once done).
    let liveIndex: Int?
    /// A section's open state, by its key in the reply.
    let isOpen: (String) -> Binding<Bool>

    var body: some View {
        if steps.count == 1, let step = steps.first {
            ActivityStepView(step: step, isLive: step.index == liveIndex, isOpen: isOpen("step-\(step.key)"))
                .disclosureGroupStyle(ActivityDisclosureStyle(.inline))
        } else {
            DisclosureGroup(isExpanded: isOpen("run-\(steps.first?.key ?? 0)")) {
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(steps, id: \.key) { step in
                        ActivityStepView(
                            step: step, isLive: step.index == liveIndex, isOpen: isOpen("step-\(step.key)"))
                    }
                }
                .disclosureGroupStyle(ActivityDisclosureStyle(.row))
            } label: {
                ActivityLabel(title, glyph: .symbol("square.3.layers.3d"), running: live != nil) { meta }
            }
            .disclosureGroupStyle(ActivityDisclosureStyle(.inline))
        }
    }

    private var live: ActivityStep? { steps.first { $0.index == liveIndex }?.step }

    private var tools: [ToolCall] {
        steps.compactMap { if case .tool(let call) = $0.step { call } else { nil } }
    }

    /// While working, the step under way; once done, what the run did.
    private var title: String {
        switch live {
        case .thinking: return String(localized: "Thinking…")
        case .tool(let call): return ToolCallTitle.title(of: call)
        case nil:
            let thought = steps.contains { if case .thinking = $0.step { true } else { false } }
            let count = tools.count
            let used =
                count == 0
                ? nil : count == 1 ? String(localized: "Used 1 tool") : String(localized: "Used \(count) tools")
            return [thought ? String(localized: "Thought") : nil, used].compactMap { $0 }
                .joined(separator: MenuOption.factSeparator)
        }
    }

    /// How many calls failed, else the tools' total time; nothing when none was recorded.
    @ViewBuilder private var meta: some View {
        let failed = tools.filter { $0.output?.isError == true }.count
        let total = tools.reduce(0) { $0 + ($1.output?.meta?.executionMs ?? 0) }
        if failed > 0 {
            StatusBadge(String(localized: "\(failed) failed"), tone: .failure)
        } else if total > 0 {
            Text(ToolCallTitle.duration(total))
        }
    }
}

/// One step: thinking or a tool call, a line that opens to show it.
struct ActivityStepView: View {
    let step: IndexedStep
    let isLive: Bool
    @Binding var isOpen: Bool

    var body: some View {
        switch step.step {
        case .thinking(let text):
            DisclosureGroup(isExpanded: $isOpen) {
                ThinkingText(text: text, isLive: isLive)
            } label: {
                ActivityLabel(
                    isLive ? String(localized: "Thinking…") : String(localized: "Thought"), glyph: .symbol("lightbulb"),
                    running: isLive)
            }
        case .tool(let call):
            DisclosureGroup(isExpanded: $isOpen) {
                ToolCallBody(call: call)
            } label: {
                ActivityLabel(
                    ToolCallTitle.title(of: call), glyph: .symbol(ToolCallTitle.symbol(of: call)),
                    running: call.isRunning
                ) {
                    if call.output?.isError == true {
                        StatusBadge(String(localized: "Failed"), tone: .failure)
                    } else if let ms = call.output?.meta?.executionMs, ms > 0 {
                        Text(ToolCallTitle.duration(ms))
                    }
                }
            }
        }
    }
}

/// The thinking as an aside: while the model still thinks, a window of a few lines that follows its newest line; in
/// full once done.
private struct ThinkingText: View {
    let text: String
    let isLive: Bool

    var body: some View {
        if isLive {
            CappedScroll(maxHeight: Layout.thinkingMaxHeight, followsEnd: true) {
                MarkdownView(text, style: .aside)
            }
        } else {
            MarkdownView(text, style: .aside)
        }
    }
}

/// Content that scrolls inside itself past `maxHeight` and is only as tall as it needs below it; `followsEnd`: it keeps
/// its newest line in view as it grows.
struct CappedScroll<Content: View>: View {
    let maxHeight: CGFloat
    var followsEnd = false
    @ViewBuilder let content: Content
    @State private var height: CGFloat = 0

    var body: some View {
        ScrollView {
            content.onGeometryChange(for: CGFloat.self) {
                $0.size.height
            } action: {
                height = $0
            }
        }
        .frame(height: min(height, maxHeight))
        .scrollBounceBehavior(.basedOnSize)
        .defaultScrollAnchor(followsEnd ? .bottom : .top, for: .sizeChanges)
    }
}
