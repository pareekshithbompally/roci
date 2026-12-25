import Bindings
import Client

extension UsageBucketSize {
    init(_ value: Bindings.UsageBucketSize) {
        switch value {
        case .day: self = .day
        case .month: self = .month
        }
    }

    var bindings: Bindings.UsageBucketSize {
        switch self {
        case .day: .day
        case .month: .month
        }
    }
}
