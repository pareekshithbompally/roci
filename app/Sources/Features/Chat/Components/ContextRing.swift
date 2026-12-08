import Client
import SwiftUI
import UI

/// How full the chat's context window is (the old app's ring), tinted by Rust's level; its figures in a facts popover.
struct ContextRing: View {
    let usage: ChatUsage
    /// What the tools add to each message (the Tools menu's figure).
    let toolTokens: Int?
    @State private var isOpen = false

    var body: some View {
        Button {
            isOpen.toggle()
        } label: {
            ProgressRing(usage.fraction, tint: tint)
        }
        .buttonStyle(.chip)
        .fixedSize()
        .help(String(localized: "Context usage \(percent)"))
        .factsPopover(isPresented: $isOpen, sections: sections)
    }

    private var sections: [FactSection] {
        var usageFacts = [
            Fact(String(localized: "Conversation so far"), tokens(usage.prompt)),
            Fact(String(localized: "Last reply"), tokens(usage.reply)),
            Fact(String(localized: "Room left"), tokens(max(usage.window - usage.used, 0))),
        ]
        if usage.cached > 0 { usageFacts.insert(Fact(String(localized: "From cache"), tokens(usage.cached)), at: 1) }
        if let toolTokens {
            usageFacts.append(Fact(String(localized: "Tools, each message"), "≈" + tokens(toolTokens)))
        }
        var sections = [
            FactSection(
                String(localized: "Context"), meter: .init(usage.fraction, tint: tint),
                facts: [Fact(percent, String(localized: "\(usage.used.formatted()) of \(usage.window.formatted())"))]),
            FactSection(facts: usageFacts),
        ]
        if let cost = usage.cost {
            var costFacts = [Fact(String(localized: "Cost so far"), cost.formatted(.currency(code: "USD")))]
            if usage.unpricedCalls > 0 {
                costFacts.append(Fact(String(localized: "Calls without a price"), usage.unpricedCalls.formatted()))
            }
            sections.append(FactSection(facts: costFacts))
        }
        return sections
    }

    private var percent: String {
        usage.fraction.formatted(.percent.precision(.fractionLength(0)))
    }

    private func tokens(_ count: Int) -> String {
        String(localized: "\(count.formatted()) tokens")
    }

    private var tint: Color {
        switch usage.level {
        case .normal: Palette.secondaryText
        case .warning: Palette.warning
        case .danger: Palette.failure
        }
    }
}
