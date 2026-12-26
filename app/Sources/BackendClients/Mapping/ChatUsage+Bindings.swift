import Bindings
import Client
import Foundation

extension ChatUsage {
    init(_ value: Bindings.ChatUsage) {
        let level: Level =
            switch value.level {
            case .normal: .normal
            case .warning: .warning
            case .danger: .danger
            }
        self.init(
            window: Int(value.window), used: Int(value.used), fraction: value.fraction, level: level,
            prompt: Int(value.prompt), cached: Int(value.cached), reply: Int(value.reply),
            cost: value.cost, unpricedCalls: Int(value.unpricedCalls)
        )
    }
}
