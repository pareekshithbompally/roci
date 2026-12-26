#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// The sidebar's activity button and its popover, shown only while there is live work.
    struct ActivityTray: View {
        let shell: ShellViewModel

        var body: some View {
            if let lead = shell.activity.view.lead {
                ActivityButton(mark: lead.mark, help: summary) { popover }
                    .transition(.opacity)
            }
        }

        /// The button's label: one task by name and percent, several by count.
        private var summary: String {
            shell.activity.summary.label(shell.activity.items)
        }

        private var popover: some View {
            let activity = shell.activity
            let clear: (title: String, run: () -> Void)? =
                activity.canClear
                ? (String(localized: "Clear Finished"), { Task { await activity.clearFinished() } }) : nil
            return ListPopover(activity.summary.heading, action: clear) {
                ForEach(shell.activity.items) { item in
                    row(item)
                }
            }
        }

        private func row(_ item: ActivityItem) -> some View {
            ActivityRow(item.name, mark: item.mark, fraction: item.fraction, actions: actions(item)) {
                detail(item)
            }
        }

        /// The step, a recording's clock, then the figures: "Recording · 12:04", "Transcribing · 2/4 · 40%".
        @ViewBuilder private func detail(_ item: ActivityItem) -> some View {
            let figures = ([item.stageLabel] + item.detailParts).joined(separator: MenuOption.factSeparator)
            if item.kind == .recording, let clock = shell.recordingClock {
                HStack(spacing: .zero) {
                    Text(figures + MenuOption.factSeparator)
                    RecordingClockText(clock)
                }
            } else {
                Text(figures)
            }
        }

        private func actions(_ item: ActivityItem) -> [ActivityRowAction] {
            item.actions.map { action in
                let button = ActivityItem.button(action)
                return ActivityRowAction(button.systemImage, help: button.help, tone: button.tone) {
                    Task { await shell.run(action, on: item) }
                }
            }
        }
    }
#endif
