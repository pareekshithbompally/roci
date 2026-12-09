import Client
import SwiftUI
import UI

/// How full the chat’s context window is, tinted by Rust’s level; its figures in a facts popover.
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
        .help(String(localized: "Context usage \(Self.percent(usage))"))
        .factsPopover(isPresented: $isOpen, sections: Self.sections(usage, toolTokens: toolTokens))
    }

    /// The model menu's line for it: the share used and the window.
    static func summary(_ usage: ChatUsage) -> String {
        String(localized: "Context \(percent(usage)) of \(usage.window.formatted(.number.notation(.compactName)))")
    }

    static func sections(_ usage: ChatUsage, toolTokens: Int?) -> [FactSection] {
        let tint = tint(usage.level)
        let percent = percent(usage)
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

    private static func percent(_ usage: ChatUsage) -> String {
        usage.fraction.formatted(.percent.precision(.fractionLength(0)))
    }

    private static func tokens(_ count: Int) -> String {
        String(localized: "\(count.formatted()) tokens")
    }

    private var tint: Color { Self.tint(usage.level) }

    private static func tint(_ level: ChatUsage.Level) -> Color {
        switch level {
        case .normal: Palette.secondaryText
        case .warning: Palette.warning
        case .danger: Palette.failure
        }
    }
}
