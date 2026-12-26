#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// A line of the reply's work that opens in the bottom sheet.
    struct ActivitySheetLine<Label: View, Content: View>: View {
        let title: String
        @Binding var isOpen: Bool
        @ViewBuilder let label: () -> Label
        @ViewBuilder let content: () -> Content

        var body: some View {
            Button {
                isOpen = true
            } label: {
                HStack(spacing: Spacing.small) {
                    label()
                    Image(systemName: "chevron.right")
                        .font(Typography.caption)
                        .foregroundStyle(Palette.tertiaryText)
                }
                .frame(minHeight: Control.touch)
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .haptic(Haptic.opened, trigger: isOpen) { $1 }
            .bottomSheet(title, height: .half, isPresented: $isOpen, content: content)
        }
    }

    /// What the reply did, a row a step; each opens its own page. It follows the work while it goes on.
    struct ActivitySheet: View {
        let steps: [IndexedStep]
        let liveIndex: Int?
        @Environment(\.toolsAwaitingApproval) private var awaitingApproval

        var body: some View {
            List(steps, id: \.key) { step in
                if case .preparing = step.step {
                    row(step)
                } else {
                    NavigationLink(value: step.key) { row(step) }
                }
            }
            .groupedCards()
            .navigationDestination(for: String.self) { key in
                if let step = steps.first(where: { $0.key == key }) {
                    Page(title: line(step).title) {
                        ActivityStepPage(step: step.step, isLive: step.index == liveIndex)
                    }
                    .navigationBarTitleDisplayMode(.inline)
                }
            }
        }

        private func row(_ step: IndexedStep) -> some View {
            let line = line(step)
            return ActivityLabel(line.title, glyph: line.glyph, running: line.running, lines: 2) {
                ActivityStepMeta(step: step.step, line: line)
            }
        }

        private func line(_ step: IndexedStep) -> ActivityLine {
            ActivityLine(step.step, isLive: step.index == liveIndex, awaiting: awaitingApproval)
        }
    }

    /// One step's page: the thinking to read, or a tool's result and what it was given.
    private struct ActivityStepPage: View {
        let step: ActivityStep
        let isLive: Bool
        @Environment(\.toolsAwaitingApproval) private var awaitingApproval

        var body: some View {
            switch step {
            case .thinking(let text):
                ScrollView {
                    MarkdownView(text)
                        .textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(Spacing.large)
                }
                .defaultScrollAnchor(isLive ? .bottom : .top)
            case .tool(let call): tool(call)
            case .waiting, .preparing: EmptyView()
            }
        }

        private func status(of call: ToolCall) -> String {
            if call.isRunning, awaitingApproval.contains(call.name) { return String(localized: "Waiting for Approval") }
            if call.output?.meta?.skipped == true { return String(localized: "Skipped") }
            return switch call.state {
            case .running: String(localized: "Running")
            case .done: String(localized: "Done")
            case .failed: String(localized: "Failed")
            case .stopped: String(localized: "Stopped")
            }
        }

        private func tool(_ call: ToolCall) -> some View {
            List {
                if let meetings = call.output?.meta?.meetings, !meetings.isEmpty {
                    Section(String(localized: "Meetings")) {
                        ForEach(meetings, id: \.id) { LabeledContent($0.title, value: $0.date) }
                    }
                } else if let output = call.output, !output.content.isEmpty {
                    Section(String(localized: "Output")) {
                        Text(output.content)
                            .font(Typography.code)
                            .foregroundStyle(call.state == .failed ? Palette.failure : Palette.primaryText)
                            .textSelection(.enabled)
                    }
                }
                Section {
                    LabeledContent(String(localized: "Status"), value: status(of: call))
                    if let ms = call.output?.meta?.executionMs, ms > 0 {
                        LabeledContent(
                            String(localized: "Took"), value: ElapsedText.format(milliseconds: Double(ms)))
                    }
                }
                if !call.arguments.isEmpty {
                    Section(String(localized: "Parameters")) {
                        ForEach(Array(call.arguments.enumerated()), id: \.offset) { _, argument in
                            LabeledContent(argument.name, value: argument.value)
                        }
                    }
                }
            }
            .groupedCards()
        }
    }
#endif
