import Bindings
import Client
import Foundation

extension ItemCounts {
    init(_ value: Bindings.ItemCounts) {
        self.init(
            meetings: Int(value.meetings),
            chats: Int(value.chats)
        )
    }
}
