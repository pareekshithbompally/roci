import Bindings
import Client
import Foundation

extension MeetingTurns {
    init(_ value: Bindings.MeetingTurns) {
        self.init(turns: value.turns.map(Turn.init), total: Int(value.total))
    }
}
