import Client
import SwiftUI
import UI

/// One run of the model's work as one line from its first step on.
struct ActivityRun: View {
    let steps: [IndexedStep]
    /// The reply's newest part while it streams (nil once done).
    let liveIndex: Int?
    /// A section's open state, by its key in the reply.
    let isOpen: (String) -> Binding<Bool>
    @Environment(\.toolsAwaitingApproval) private var awaitingApproval

    var body: some View {
        #if os(iOS)
            ActivitySheetLine(title: String(localized: "Activity"), isOpen: opened) {
                label
            } content: {
                ActivitySheet(steps: steps, liveIndex: liveIndex)
            }
            .allowsHitTesting(!isWaiting)
        #else
            DisclosureGroup(isExpanded: opened) {
                if let only {
                    ActivityStepContent(step: only.step, isLive: only.index == liveIndex)
                } else {
                    VStack(alignment: .leading, spacing: 0) {
                        ForEach(steps, id: \.key) { step in
                            ActivityStepView(
                                step: step, isLive: step.index == liveIndex, isOpen: isOpen("step-\(step.key)"))
                        }
                    }
                    .disclosureGroupStyle(ActivityDisclosureStyle(.row))
                }
            } label: {
                label
            }
            .disclosureGroupStyle(ActivityDisclosureStyle(.inline))
            .allowsHitTesting(!isWaiting)
        #endif
    }

    private var opened: Binding<Bool> { isOpen("run-\(steps.first?.key ?? "")") }

    /// One label throughout, so the second step rolls the words over rather than replacing the line.
    private var label: some View {
        let line = only.map { ActivityLine($0.step, isLive: $0.index == liveIndex, awaiting: awaitingApproval) }
        return ActivityLabel(
            line?.title ?? title, glyph: line?.glyph ?? .symbol("square.3.layers.3d"),
            running: line?.running ?? (live != nil)
        ) {
            if let only, let line { ActivityStepMeta(step: only.step, line: line) } else { meta }
        }
    }

    /// Nothing to open yet.
    private var isWaiting: Bool { if case .waiting = only?.step { true } else { false } }

    /// The run's one step, while it has only one.
    private var only: IndexedStep? { steps.count == 1 ? steps.first : nil }

    private var live: ActivityStep? { steps.first { $0.index == liveIndex }?.step }

    private var tools: [ToolCall] {
        steps.compactMap { if case .tool(let call) = $0.step { call } else { nil } }
    }

    /// While working, the step under way; once done, what the run did.
    private var title: String {
        if let live { return ActivityLine(live, isLive: true, awaiting: awaitingApproval).title }
        let thought = steps.contains { if case .thinking = $0.step { true } else { false } }
        let count = tools.count
        let used =
            count == 0
            ? nil : count == 1 ? String(localized: "Used 1 tool") : String(localized: "Used \(count) tools")
        return [thought ? String(localized: "Thought") : nil, used].compactMap { $0 }
            .joined(separator: MenuOption.factSeparator)
    }

    /// How many calls failed, or that one was stopped, else the tools' total time; nothing when none was recorded.
    @ViewBuilder private var meta: some View {
        let failed = tools.filter { $0.state == .failed }.count
        let total = tools.reduce(0) { $0 + ($1.output?.meta?.executionMs ?? 0) }
        if failed > 0 {
            StatusBadge(String(localized: "\(failed) failed"), tone: .failure)
        } else if tools.contains(where: { $0.state == .stopped }) {
            StatusBadge(String(localized: "Stopped"), tone: .neutral)
        } else if total > 0 {
            Text(ElapsedText.format(milliseconds: Double(total)))
        }
    }
}

/// A step's line: its words, symbol and whether it shimmers (a call waiting for approval holds still).
struct ActivityLine {
    let title: String
    let glyph: Glyph
    let running: Bool
    /// A call waiting for the user's permission.
    let waits: Bool

    init(_ step: ActivityStep, isLive: Bool, awaiting: Set<String>) {
        switch step {
        case .waiting(let wait):
            title = wait.title
            glyph = .symbol("ellipsis")
            running = true
            waits = false
        case .thinking:
            title = isLive ? String(localized: "Thinking…") : String(localized: "Thought")
            glyph = .symbol("lightbulb")
            running = isLive
            waits = false
        case .preparing(let call):
            title = ToolCallTitle.preparing(call)
            glyph = .symbol(ToolCallTitle.symbol(of: call))
            running = true
            waits = false
        case .tool(let call):
            waits = call.isRunning && awaiting.contains(call.name)
            title = ToolCallTitle.title(of: call)
            glyph = .symbol(ToolCallTitle.symbol(of: call))
            running = call.isRunning && !waits
        }
    }
}

/// A step's facts on its line: a call waiting, failed, stopped or skipped, else its time.
struct ActivityStepMeta: View {
    let step: ActivityStep
    let line: ActivityLine

    var body: some View {
        if case .waiting(let wait) = step {
            WaitMeta(wait: wait)
        } else if case .tool(let call) = step {
            if line.waits {
                StatusBadge(String(localized: "Waiting for Approval"), tone: .warning)
            } else if call.state == .failed {
                StatusBadge(String(localized: "Failed"), tone: .failure)
            } else if call.state == .stopped {
                StatusBadge(String(localized: "Stopped"), tone: .neutral)
            } else if call.output?.meta?.skipped == true {
                StatusBadge(String(localized: "Skipped"), tone: .neutral)
            } else if let ms = call.output?.meta?.executionMs, ms > 0 {
                Text(ElapsedText.format(milliseconds: Double(ms)))
            }
        }
    }
}

/// Beside a reply's wait: a model's load as a ring, or the seconds counted once one has passed.
private struct WaitMeta: View {
    let wait: ReplyWait

    var body: some View {
        if let percent = wait.percent {
            ProgressRing(Double(percent) / 100)
        } else if let since = wait.since {
            TimelineView(.periodic(from: since, by: Motion.clockTick)) { context in
                if let elapsed = ReplyWords.elapsed(since: since, at: context.date) { Text(elapsed) }
            }
        }
    }
}

/// What a step opens to: the thinking, or the call's input and result; a call still being written has nothing yet.
struct ActivityStepContent: View {
    let step: ActivityStep
    let isLive: Bool

    var body: some View {
        switch step {
        case .thinking(let text): ThinkingText(text: text, isLive: isLive)
        case .tool(let call): ToolCallBody(call: call)
        case .waiting, .preparing: EmptyView()
        }
    }
}

/// One step in an open run: a line that opens to show it; a call still being written, a line with nothing yet to open.
struct ActivityStepView: View {
    let step: IndexedStep
    let isLive: Bool
    @Binding var isOpen: Bool
    @Environment(\.toolsAwaitingApproval) private var awaitingApproval

    var body: some View {
        let line = ActivityLine(step.step, isLive: isLive, awaiting: awaitingApproval)
        let label = ActivityLabel(line.title, glyph: line.glyph, running: line.running) {
            ActivityStepMeta(step: step.step, line: line)
        }
        if case .preparing = step.step {
            label
        } else {
            DisclosureGroup(isExpanded: $isOpen) {
                ActivityStepContent(step: step.step, isLive: isLive)
            } label: {
                label
            }
        }
    }
}

/// The thinking as an aside: while the model still thinks, a window of a few lines that follows its newest line.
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

extension EnvironmentValues {
    /// The tool calls waiting for the user's permission, by `ToolCall.name` (unique in a reply).
    @Entry var toolsAwaitingApproval: Set<String> = []
}
